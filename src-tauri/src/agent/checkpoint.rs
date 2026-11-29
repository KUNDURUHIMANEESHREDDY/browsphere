//! Crash-safe local graph journal. No raw task, URLs, page text, form values,
//! actions or tool results are persisted. Only read-only destination checks
//! can be resumed, after explicit user request and fresh native observation.
use anyhow::{ensure,Context,Result};
use rusqlite::{params,Connection,OptionalExtension};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use super::{adaptive_graph::{WorkflowGraph,Kind,State,Receipt},dom_extractor::DomSnapshot,evidence_verifier::{VerificationReport,GroundedFinding},orchestrator::{TaskPlan,Specialist}};
use std::path::Path;
use uuid::Uuid;
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResumeProof{goal_hash:String,page_hash:String}
fn digest(parts:&[&str])->String{
 let mut h=Sha256::new();
 for part in parts{h.update((part.len() as u64).to_be_bytes());h.update(part.as_bytes());}
 format!("{:x}",h.finalize())
}
fn eligible_page(p:&DomSnapshot)->bool{
 url::Url::parse(&p.origin).ok().is_some_and(|u|
 u.scheme()=="https"&&u.host_str().is_some()&&u.username().is_empty()&&u.password().is_none()&&u.query().is_none()&&u.fragment().is_none())
 && !super::deliberation::error_page(p)&&!super::deliberation::search_listing(p)
 && !p.text_excerpt.starts_with("Active dialog:")&&!p.title.trim().is_empty()
 && !p.interactive_nodes.iter().any(|n|n.is_sensitive)
}
pub fn resumable_goal(goal:&str)->bool{
 super::policy::requested_navigation_url(goal).is_some()||
 (super::deliberation::read_only(goal)&&
 (super::evidence_verifier::requested_named_link_title(goal).is_some()||super::evidence_verifier::requested_named_result_title(goal).is_some()||super::research::subject(goal).is_some()))
}
fn graph_ready(graph:&WorkflowGraph)->bool{
 graph.validate().is_ok()&&graph.nodes.iter().filter(|n|n.kind==Kind::Verification).count()==1&&
 graph.nodes.iter().all(|n|match n.kind{
  Kind::Verification=>matches!(n.state,State::Active|State::Completed),
  Kind::Browser|Kind::Recovery|Kind::Observation=>n.state==State::Completed,
  _=>false
 })
}
impl ResumeProof{
 /// Only call after the original native destination verifier passes.
 pub fn from_checked_destination(goal:&str,page:&DomSnapshot,graph:&WorkflowGraph)->Option<Self>{
  (resumable_goal(goal)&&eligible_page(page)&&graph_ready(graph)&&
   (super::research::subject(goal).is_none()||super::research::matches_subject(goal,page))).then(||Self{
   goal_hash:digest(&[goal.trim()]),page_hash:digest(&[&page.origin,&page.title])
  })
 }
 fn matches(&self,goal:&str,page:&DomSnapshot)->bool{
  resumable_goal(goal)&&eligible_page(page)&&self.goal_hash==digest(&[goal.trim()])&&self.page_hash==digest(&[&page.origin,&page.title])
 }
}
pub fn requested(goal:&str)->bool{goal.trim().starts_with("resume checkpoint ")}
pub fn parse(goal:&str)->Result<(Uuid,&str)>{
 let tail=goal.trim().strip_prefix("resume checkpoint ").context("Expected resume checkpoint")?;
 let (id,goal)=tail.split_once(' ').context("Use resume checkpoint <run ID> <original task>")?;
 let goal=goal.trim();ensure!(!goal.is_empty()&&goal.len()<=2000&&resumable_goal(goal),"Only explicit supported read-only navigation or single-document research checkpoints can be resumed");
 Ok((Uuid::parse_str(id)?,goal))
}
/// Explicit, single-source read-only research continuation. Persist only
/// cryptographic digests and the stage number, never source URLs, quotes,
/// user text, model plans, actions, credentials, or page contents.
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct ResearchReceipt {
 goal_hash:String, plan_hash:String, page_hash:String, next_stage:usize,
}
fn plan_digest(plan:&TaskPlan)->String{
 let stages=plan.stages.iter().map(|s|
  format!("{:?}\0{}\0{}",s.specialist,s.objective,s.success_criteria))
  .collect::<Vec<_>>();
 digest(&stages.iter().map(String::as_str).collect::<Vec<_>>())
}
fn eligible_research_stage(goal:&str,plan:&TaskPlan,next:usize,page:&DomSnapshot)->bool{
 next==1 && super::deliberation::read_only(goal)
 && plan.goal==goal && plan.stages.len()>=3
 && matches!(plan.stages[0].specialist,Specialist::Browser|Specialist::Research)
 && matches!(plan.stages[1].specialist,Specialist::Browser|Specialist::Research)
 && plan.stages.last().is_some_and(|s|s.specialist==Specialist::Verification)
 && eligible_page(page) && page.text_excerpt.trim().chars().count()>=80
 && super::browser_skills::extraction::capture(page).is_some()
}
pub fn requested_research(goal:&str)->bool{goal.trim().starts_with("resume research ")}
pub fn parse_research(goal:&str)->Result<(Uuid,String)>{
 let tail=goal.trim().strip_prefix("resume research ").context("Expected resume research command")?;
 let (id,original)=tail.split_once(' ').context("Use resume research <run ID> <original task>")?;
 let original=original.trim();
 ensure!(!original.is_empty()&&original.chars().count()<=2000
  && super::deliberation::read_only(original),
  "Only explicitly requested, read-only research can resume");
 Ok((Uuid::parse_str(id)?,original.to_owned()))
}
pub struct Store{conn:Connection}
impl Store{
 pub fn open(path:&Path)->Result<Self>{
  let conn=Connection::open(path)?;
  conn.busy_timeout(std::time::Duration::from_secs(2))?;
  conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;
   CREATE TABLE IF NOT EXISTS workflow_checkpoints(run_id TEXT PRIMARY KEY,revision INTEGER NOT NULL,graph_json TEXT NOT NULL,proof_json TEXT,updated INTEGER NOT NULL);
   CREATE TABLE IF NOT EXISTS research_stage_receipts(run_id TEXT PRIMARY KEY,proof_json TEXT NOT NULL,updated INTEGER NOT NULL);")?;
  let store=Self{conn};store.prune()?;Ok(store)
 }
 fn prune(&self)->Result<()>{
  self.conn.execute("DELETE FROM workflow_checkpoints WHERE updated < unixepoch()-86400",[])?;
  self.conn.execute("DELETE FROM research_stage_receipts WHERE updated < unixepoch()-86400",[])?;
  self.conn.execute("DELETE FROM workflow_checkpoints WHERE run_id IN (SELECT run_id FROM workflow_checkpoints ORDER BY updated DESC,rowid DESC LIMIT -1 OFFSET 100)",[])?;
  self.conn.execute("DELETE FROM research_stage_receipts WHERE run_id IN (SELECT run_id FROM research_stage_receipts ORDER BY updated DESC,rowid DESC LIMIT -1 OFFSET 100)",[])?;
  Ok(())
 }
 /// Written only AFTER an observed, native StageGate completed the first
 /// acquisition stage. The graph is for stage state validation, not replay.
 pub fn save_research(&mut self,run:Uuid,goal:&str,plan:&TaskPlan,next:usize,
  page:&DomSnapshot,graph:&WorkflowGraph)->Result<bool>{
  if !eligible_research_stage(goal,plan,next,page) {return Ok(false)}
  graph.validate()?;
  // The native graph may contain appended observation/recovery receipts.
  // Those are checked stage-repair prerequisites, NOT replayable actions.
  // Require that each original specialist retains its original position,
  // and every extra node has already completed its own safe receipt.
  ensure!(graph.nodes.len()>=plan.stages.len()
   && graph.nodes.iter().take(plan.stages.len()).enumerate().all(|(i,n)|{
       let expected=if plan.stages[i].specialist==Specialist::Verification
           {Kind::Verification}else{Kind::Browser};
       n.kind==expected && (if i==0{
           n.state==State::Completed && n.receipt==Some(Receipt::StageGate)
       }else if i==1{
           n.state==State::Active && n.receipt.is_none()
       }else{
           n.state==State::Pending && n.receipt.is_none()
       })
   })
   && graph.nodes.iter().skip(plan.stages.len()).all(|n|
       matches!(n.kind,Kind::Recovery|Kind::Observation)
       && n.state==State::Completed
       && matches!((n.kind,n.receipt),
           (Kind::Recovery,Some(Receipt::ObservedProgress))
           |(Kind::Observation,Some(Receipt::NativeObservation)))),
   "Research checkpoint must follow a checked source StageGate and completed recovery receipts");
  let proof=ResearchReceipt{
   goal_hash:digest(&[goal.trim()]), plan_hash:plan_digest(plan),
   page_hash:digest(&[&page.origin,&page.title,&page.text_excerpt]),
   next_stage:next,
  };
  self.conn.execute("INSERT INTO research_stage_receipts(run_id,proof_json,updated)
   VALUES (?1,?2,unixepoch())
   ON CONFLICT(run_id) DO UPDATE SET proof_json=excluded.proof_json,updated=excluded.updated",
   params![run.to_string(),serde_json::to_string(&proof)?])?;
  self.prune()?;
  Ok(true)
 }
 /// Reject stale, altered and mismatched research before any browser action.
 /// Rehydration uses only the newly observed, original live WebView page.
 pub fn load_research(&mut self,id:Uuid,goal:&str,plan:&TaskPlan,page:&DomSnapshot)->Result<usize>{
  self.prune()?;
  let raw:Option<String>=self.conn.query_row(
   "SELECT proof_json FROM research_stage_receipts WHERE run_id=?1",
   [id.to_string()],|r|r.get(0)).optional()?;
  let raw=raw.context("Research stage checkpoint missing or expired")?;
  ensure!(raw.len()<=1024,"Research checkpoint size invalid");
  let proof:ResearchReceipt=serde_json::from_str(&raw)?;
  ensure!(eligible_research_stage(goal,plan,proof.next_stage,page)
   && proof.goal_hash==digest(&[goal.trim()])
   && proof.plan_hash==plan_digest(plan)
   && proof.page_hash==digest(&[&page.origin,&page.title,&page.text_excerpt]),
   "Original goal, plan or fresh live source differs; no actions replayed");
  super::evidence_verifier::check_navigation_result(&page.origin,page)
   .map_err(anyhow::Error::msg)?;
  Ok(proof.next_stage)
 }
 pub fn save(&mut self,run:Uuid,graph:&WorkflowGraph,proof:Option<&ResumeProof>)->Result<()>{
  graph.validate()?;
  let encoded=serde_json::to_string(graph)?;
  let proof=proof.filter(|_|graph_ready(graph)).map(serde_json::to_string).transpose()?;
  let tx=self.conn.transaction()?;
  tx.execute("INSERT INTO workflow_checkpoints(run_id,revision,graph_json,proof_json,updated) VALUES (?1,?2,?3,?4,unixepoch()) ON CONFLICT(run_id) DO UPDATE SET revision=excluded.revision,graph_json=excluded.graph_json,proof_json=excluded.proof_json,updated=excluded.updated WHERE excluded.revision>=workflow_checkpoints.revision",params![run.to_string(),graph.revision,encoded,proof])?;
  tx.commit()?;self.prune()
 }
 fn load_checked(&mut self,id:Uuid,goal:&str,page:&DomSnapshot)->Result<(WorkflowGraph,ResumeProof)>{
  self.prune()?;
  let row:Option<(String,Option<String>)>=self.conn.query_row("SELECT graph_json,proof_json FROM workflow_checkpoints WHERE run_id=?1",[id.to_string()],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
  let (raw,proof)=row.context("Checkpoint missing or expired")?;
  ensure!(raw.len()<=32768,"Invalid checkpoint size");
  let graph:WorkflowGraph=serde_json::from_str(&raw)?;
  graph.validate()?;ensure!(graph_ready(&graph),"Checkpoint has unresolved or uncertain work; no replay");
  let proof:ResumeProof=serde_json::from_str(&proof.context("Checkpoint has no safe recovery receipt")?)?;
  ensure!(proof.matches(goal,page),"Original task or live destination differs; no actions replayed");
  super::evidence_verifier::check_navigation_result(&page.origin,page).map_err(anyhow::Error::msg)?;
  if super::policy::requested_navigation_url(goal).is_none(){
   ensure!(page.text_excerpt.trim().chars().count()>=40,"Fresh title evidence is insufficient");
  }
  Ok((graph,proof))
 }
 pub fn begin_research(&mut self,id:Uuid,goal:&str,page:&DomSnapshot)->Result<(WorkflowGraph,ResumeProof,usize)>{
  ensure!(super::research::matches_subject(goal,page),"Fresh research subject does not match");
  let (mut graph,proof)=self.load_checked(id,goal,page)?;
  let node=graph.renew_verification()?;
  Ok((graph,proof,node))
 }
 pub fn recover(&mut self,id:Uuid,goal:&str,page:&DomSnapshot)->Result<(WorkflowGraph,VerificationReport)>{
  ensure!(super::research::subject(goal).is_none(),"Factual recovery requires independent research verification");
  let (mut graph,proof)=self.load_checked(id,goal,page)?;
  let mut report=if let Some(target)=super::policy::requested_navigation_url(goal){
   super::evidence_verifier::verify_direct_navigation(target.as_str(),page).map_err(anyhow::Error::msg)?
  }else{
   // The prior native verifier established the actual click/search destination.
   // Exact fresh URL/title re-observation verifies this narrow title-only claim.
   VerificationReport{status:"evidence_checked",summary:format!("Re-observed the checked destination: {}.",page.title),findings:vec![GroundedFinding{claim:"The previously checked destination is currently visible".into(),url:page.origin.clone(),quote:format!("Observed document title: {}",page.title)}],limitations:"Revalidation of a prior checked read-only destination, not a new click or factual research.".into()}
  };
  if let Some(i)=graph.nodes.iter().position(|n|n.kind==Kind::Verification&&n.state==State::Active){
   graph.complete(i,Receipt::FinalReport)?;
  }
  ensure!(graph.is_complete(),"Checkpoint still incomplete");
  report.limitations.push_str(" Recovered without replaying browser actions or MCP calls.");
  // Persist only after fresh independent observation passes.
  self.save(id,&graph,Some(&proof))?;
  Ok((graph,report))
 }
 pub fn clear(path:&Path)->Result<()>{
  if path.exists(){let store=Self::open(path)?;store.conn.execute("DELETE FROM workflow_checkpoints",[])?;
   store.conn.execute("DELETE FROM research_stage_receipts",[])?;}
  Ok(())
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 fn page()->DomSnapshot{DomSnapshot{structure: Default::default(), origin:"https://example.org/".into(),title:"Example Domain".into(),text_excerpt:"This domain is for use in illustrative examples in documents.".into(),interactive_nodes:vec![]}}
 #[test]fn restart_recovery_requires_original_goal_and_fresh_destination(){
  let dir=std::env::temp_dir().join(format!("lucia-checkpoint-test-{}",Uuid::new_v4()));std::fs::create_dir_all(&dir).unwrap();
  let path=dir.join("checkpoint.sqlite3");let id=Uuid::new_v4();
  let mut g=WorkflowGraph::chain(&[Kind::Browser,Kind::Verification]).unwrap();
  g.describe(0,"raw private objective must not persist","example").unwrap();
  g.start(0).unwrap();g.complete(0,Receipt::StageGate).unwrap();g.start(1).unwrap();
  let proof=ResumeProof::from_checked_destination("Open example.org",&page(),&g).unwrap();
  {let mut store=Store::open(&path).unwrap();store.save(id,&g,Some(&proof)).unwrap();}
  {let mut store=Store::open(&path).unwrap();
   let raw:String=store.conn.query_row("SELECT graph_json FROM workflow_checkpoints",[],|r|r.get(0)).unwrap();
   assert!(!raw.contains("private objective"));
   assert!(store.recover(id,"Open example.com",&page()).is_err());
   let mut wrong=page();wrong.title="Access Denied".into();
   assert!(store.recover(id,"Open example.org",&wrong).is_err());
   let (g,report)=store.recover(id,"Open example.org",&page()).unwrap();
   assert!(g.is_complete());assert_eq!(report.status,"evidence_checked");
   assert!(report.limitations.contains("without replaying"));
  }
  Store::clear(&path).unwrap();let _=std::fs::remove_dir_all(dir);
 }
 #[test]fn stale_revision_and_tampered_receipts_are_rejected(){
  let mut g=WorkflowGraph::chain(&[Kind::Browser,Kind::Verification]).unwrap();
  g.start(0).unwrap();let stale=g.clone();
  g.complete(0,Receipt::StageGate).unwrap();g.start(1).unwrap();
  let proof=ResumeProof::from_checked_destination("Open example.org",&page(),&g).unwrap();
  let mut store=Store::open(Path::new(":memory:")).unwrap();let id=Uuid::new_v4();
  store.save(id,&g,Some(&proof)).unwrap();store.save(id,&stale,None).unwrap();
  assert!(store.recover(id,"Open example.org",&page()).is_ok());
  let mut bad=g.clone();bad.nodes[0].receipt=Some(Receipt::FinalReport);
  assert!(store.save(id,&bad,Some(&proof)).is_err());
  store.conn.execute("UPDATE workflow_checkpoints SET updated=0",[]).unwrap();
  assert!(store.recover(id,"Open example.org",&page()).is_err());
 }
 #[test]fn factual_checkpoint_requires_new_verification_not_title_only(){
  let gtext="Search for Neptune and open its article. Report its planet type.";
  let mut p=page();p.origin="https://example.org/wiki/Neptune".into();p.title="Neptune - Encyclopedia".into();p.text_excerpt="Neptune is an ice giant in the outer Solar System. It is the eighth planet from the Sun.".into();
  let mut g=WorkflowGraph::chain(&[Kind::Browser,Kind::Verification]).unwrap();g.start(0).unwrap();g.complete(0,Receipt::StageGate).unwrap();g.start(1).unwrap();g.complete(1,Receipt::FinalReport).unwrap();
  let proof=ResumeProof::from_checked_destination(gtext,&p,&g).unwrap();
  let mut store=Store::open(Path::new(":memory:")).unwrap();let id=Uuid::new_v4();store.save(id,&g,Some(&proof)).unwrap();
  assert!(store.recover(id,gtext,&p).is_err());
  let (renewed,_,node)=store.begin_research(id,gtext,&p).unwrap();assert_eq!(renewed.nodes[node].state,State::Active);assert_eq!(renewed.nodes[0].state,State::Completed);
  p.title="Help page".into();assert!(store.begin_research(id,gtext,&p).is_err());
 }
 #[test]fn unfinished_or_consequential_graph_cannot_resume(){
  let mut g=WorkflowGraph::chain(&[Kind::Browser,Kind::Verification]).unwrap();g.start(0).unwrap();
  assert!(ResumeProof::from_checked_destination("Open example.org",&page(),&g).is_none());
  g.complete(0,Receipt::StageGate).unwrap();g.start(1).unwrap();
  assert!(ResumeProof::from_checked_destination("Book train tickets",&page(),&g).is_none());
  let proof=ResumeProof::from_checked_destination("Open example.org",&page(),&g).unwrap();
  let mut store=Store::open(Path::new(":memory:")).unwrap();let id=Uuid::new_v4();
  g.stop(true);store.save(id,&g,Some(&proof)).unwrap();
  assert!(store.recover(id,"Open example.org",&page()).is_err());
 }
}


#[cfg(test)]
mod research_stage_restart_regression {
    use super::*;
    use crate::agent::orchestrator::parse_generated_plan;
    fn plan() -> TaskPlan {
        parse_generated_plan("Find a public technical comparison between two references",
            r#"{"stages":[
              {"specialist":"research","objective":"Find first reference","success_criteria":"Observe first reference"},
              {"specialist":"research","objective":"Find second reference","success_criteria":"Observe second reference"}]}"#
        ).unwrap()
    }
    fn source() -> DomSnapshot {
        DomSnapshot {
            structure:Default::default(),
            origin:"https://docs.example.org/reference/first".into(),
            title:"Public technical reference".into(),
            text_excerpt:"An independently observed public source with a sufficiently detailed explanation of the first technical reference, supporting relevant factual comparison and precise excerpts.".into(),
            interactive_nodes:vec![],
        }
    }
    fn stage_graph() -> WorkflowGraph {
        let mut graph=WorkflowGraph::chain(&[Kind::Browser,Kind::Browser,Kind::Verification]).unwrap();
        graph.start(0).unwrap();
        graph.complete(0,Receipt::StageGate).unwrap();
        graph.start(1).unwrap();
        graph
    }
    #[test]
    fn resume_requires_same_goal_plan_and_fresh_full_source() {
        let original=plan();
        let page=source();
        let mut store=Store::open(Path::new(":memory:")).unwrap();
        let id=Uuid::new_v4();
        assert!(store.save_research(id,&original.goal,&original,1,&page,&stage_graph()).unwrap());
        assert_eq!(store.load_research(id,&original.goal,&original,&page).unwrap(),1);
        let mut mutated=page.clone();
        mutated.text_excerpt.push_str(" Changed after restart.");
        assert!(store.load_research(id,&original.goal,&original,&mutated).is_err());
        mutated=page.clone();mutated.origin="https://docs.example.org/reference/other".into();
        assert!(store.load_research(id,&original.goal,&original,&mutated).is_err());
        let mut altered_plan=plan();
        altered_plan.stages[1].objective.push_str(" and submit private data");
        assert!(store.load_research(id,&original.goal,&altered_plan,&page).is_err());
        assert!(store.load_research(id,"Find an unrelated private document",&original,&page).is_err());
        assert!(store.load_research(Uuid::new_v4(),&original.goal,&original,&page).is_err());
        let raw:String=store.conn.query_row(
            "SELECT proof_json FROM research_stage_receipts WHERE run_id=?1",
            [id.to_string()], |r|r.get(0)).unwrap();
        assert!(!raw.contains("docs.example.org"));
        assert!(!raw.contains("technical reference"));
        assert!(!raw.contains(&original.goal));
        assert!(!raw.contains("explanation"));
        assert_eq!(store.conn.query_row(
            "SELECT count(*) FROM research_stage_receipts", [], |r|r.get::<_,i64>(0)
        ).unwrap(),1);
    }

    #[test]
    fn completed_native_recovery_nodes_do_not_block_a_checked_research_checkpoint() {
        let original=plan();let live=source();
        let mut graph=WorkflowGraph::new(vec![
            (Kind::Browser,vec![]),
            (Kind::Browser,vec![0]),
            (Kind::Verification,vec![1]),
            (Kind::Observation,vec![0]),
            (Kind::Recovery,vec![3]),
        ]).unwrap();
        graph.start(0).unwrap();
        graph.complete(0,Receipt::StageGate).unwrap();
        graph.start(3).unwrap();
        graph.complete(3,Receipt::NativeObservation).unwrap();
        graph.start(4).unwrap();
        graph.complete(4,Receipt::ObservedProgress).unwrap();
        graph.start(1).unwrap();
        let mut store=Store::open(Path::new(":memory:")).unwrap();
        let id=Uuid::new_v4();
        assert!(store.save_research(id,&original.goal,&original,1,&live,&graph).unwrap());
        assert_eq!(store.load_research(id,&original.goal,&original,&live).unwrap(),1);
        let mut pending=graph.clone();
        pending.nodes[4].state=State::Active;
        pending.nodes[4].receipt=None;
        assert!(store.save_research(Uuid::new_v4(),&original.goal,
            &original,1,&live,&pending).is_err(),
            "An incomplete recovery graph cannot create a restart receipt");
    }

    #[test]
    fn clear_erases_both_legacy_and_research_checkpoint_tables() {
        let dir=std::env::temp_dir().join(format!("lucia-research-clear-{}",Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path=dir.join("checkpoints.sqlite3");
        let original=plan();let live=source();let id=Uuid::new_v4();
        {
            let mut store=Store::open(&path).unwrap();
            assert!(store.save_research(id,&original.goal,&original,1,&live,&stage_graph()).unwrap());
            assert_eq!(store.load_research(id,&original.goal,&original,&live).unwrap(),1);
        }
        Store::clear(&path).unwrap();
        {
            let mut store=Store::open(&path).unwrap();
            assert!(store.load_research(id,&original.goal,&original,&live).is_err());
            let count:i64=store.conn.query_row("SELECT count(*) FROM research_stage_receipts",[],|r|r.get(0)).unwrap();
            assert_eq!(count,0);
        }
        let _=std::fs::remove_dir_all(dir);
    }

    #[test]
    fn refuses_unfinished_graph_sensitive_forms_and_unsafe_resume_goal() {
        let original=plan();
        let page=source();
        let mut store=Store::open(Path::new(":memory:")).unwrap();
        let id=Uuid::new_v4();
        let mut unfinished=stage_graph();
        unfinished.nodes[0].receipt=None;
        assert!(store.save_research(id,&original.goal,&original,1,&page,&unfinished).is_err());
        assert!(!store.save_research(id,&original.goal,&original,2,&page,&stage_graph()).unwrap());
        let mut unsafe_page=page.clone();
        unsafe_page.origin="https://docs.example.org/?session=private".into();
        assert!(!store.save_research(id,&original.goal,&original,1,&unsafe_page,&stage_graph()).unwrap());
        unsafe_page=page.clone();unsafe_page.text_excerpt.clear();
        assert!(!store.save_research(id,&original.goal,&original,1,&unsafe_page,&stage_graph()).unwrap());
        let cmd=format!("resume research {} {}",id,original.goal);
        assert_eq!(parse_research(&cmd).unwrap().0,id);
        assert!(parse_research(&format!("resume research {} Buy and submit payment",id)).is_err());
        assert!(parse_research("resume research invalid Find two sources").is_err());
        assert!(!requested("resume research "));
        assert!(requested_research(&cmd));
        assert!(!requested_research("Find two public sources"));
    }
}
