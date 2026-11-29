//! Run-scoped semantic perception and progress tracking. No model decision
//! here authorizes an action; the fresh DOM binder and policy remain mandatory.
use super::{dom_extractor::{DomNodeSummary,DomSnapshot},policy::BrowserAction};
use std::{collections::{HashMap,HashSet,VecDeque},hash::{Hash,Hasher}};
use serde_json::{json,Value};

fn norm(s:&str)->String{s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()}
fn tokens(s:&str)->HashSet<String>{
    s.split(|c:char|!c.is_alphanumeric()).filter(|s|!s.is_empty())
        .map(str::to_lowercase).collect()
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
enum Kind{Input,Choice,Calendar,Submit,Editor,Link,Button,Other}
fn kind(n:&DomNodeSummary)->Kind{
    let label=norm(&n.label);let words=tokens(&label);
    if n.role=="option" || n.role=="radio" || n.role=="checkbox" {Kind::Choice}
    else if n.search_state.as_deref()==Some("read_only") || words.contains("date") || words.contains("calendar"){Kind::Calendar}
    else if n.is_submit || matches!(label.as_str(),"search"|"find"|"continue"|"next"){Kind::Submit}
    else if n.tag=="textarea" || (n.role=="textbox"&&n.bbox.as_ref().is_some_and(|b|b.height>=72.0)){Kind::Editor}
    else if matches!(n.tag.as_str(),"input"|"select") || matches!(n.role.as_str(),"textbox"|"searchbox"|"combobox"){Kind::Input}
    else if n.tag=="a"||n.role=="link"{Kind::Link}
    else if n.role=="button"||n.tag=="button"{Kind::Button}
    else{Kind::Other}
}
/// Score by affordance and task vocabulary, not DOM order or a particular site.
pub fn rank(page:&DomSnapshot,goal:&str,limit:usize)->Vec<DomNodeSummary>{
    let g=tokens(goal);
    let form_intent=["find","search","fill","select","choose","filter","book","compare"].iter().any(|w|g.contains(*w));
    let writing=g.contains("write")||g.contains("draft");
    let mut scored:Vec<_>=page.interactive_nodes.iter().enumerate().map(|(i,n)|{
        let label=tokens(&n.label);
        let mut score=label.intersection(&g).filter(|w|w.len()>2&&!matches!(w.as_str(),"the"|"and"|"for"|"this"|"with"|"page")).count().min(5) as i32*7;
        let k=kind(n);
        // Prefer semantically matching links for research, even if a
        // generic search input or navigation menu is present.
        if super::deliberation::read_only(goal) && matches!(k,Kind::Link) {
            let href=n.href.as_deref().and_then(|s|url::Url::parse(s).ok()).map(|u|u.path().replace(['-','_','/']," ")).unwrap_or_default();
            score+=relevance(goal,&format!("{} {href}",n.label)).min(6) as i32*20;
            if ["pricing","sign up","sign in","log in","careers","cookie","privacy policy","contact sales","subscribe"].iter().any(|v|norm(&n.label).contains(v))&&relevance(goal,&n.label)==0 {score-=55;}
        }
        score+=match k{
            Kind::Input if form_intent=>42,Kind::Choice=>38,Kind::Calendar if form_intent=>30,
            Kind::Submit if form_intent=>18,Kind::Editor if writing=>65,Kind::Input=>9,_=>0
        };
        if form_intent&&matches!(k,Kind::Input|Kind::Button|Kind::Other)&&
            ["from","to","origin","destination","departure","arrival","location","station","city","date","check-in","check-out","start","end"]
            .iter().any(|w|label.contains(*w)&&g.contains(*w)){score+=28;}
        if n.search_state.as_deref()==Some("empty"){score+=15;}
        if n.search_state.as_deref()==Some("blocked_submit"){score-=30;}
        if n.bbox.as_ref().is_some_and(|b|b.in_viewport){score+=8;}
        if n.is_sensitive{score-=70;}
        if label.is_empty(){score-=10;}
        (i,score,n)
    }).collect();
    scored.sort_by(|a,b|b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    scored.truncate(limit);
    // Keep the highest relevance controls first so compact model context cannot
    // lose them again. Link-only goals retain native reading order.
    if !form_intent&&!writing&&!super::deliberation::read_only(goal){scored.sort_by_key(|x|x.0);}
    scored.into_iter().map(|(_,_,n)|n.clone()).collect()
}
/// Preserve original-goal ranking, but prefer controls relevant to the
/// currently assigned objective. This is advisory, not authorization.
pub fn stage_focus(goal:&str,objective:&str)->HashSet<String>{
    let wanted=objective_words(objective);
    let original=objective_words(goal);
    wanted.intersection(&original).cloned().collect()
}
pub fn stage_relevance(goal:&str,objective:&str,text:&str)->usize{
    let focus=stage_focus(goal,objective);
    focus.intersection(&tokens(text)).count()
}
/// A snippet is discovery evidence only. It can rank an actual observed link,
/// but cannot establish a fact or grant navigation permission.
pub fn result_context<'a>(page:&'a DomSnapshot,node:&DomNodeSummary)->Option<&'a str>{
    if node.is_sensitive||node.is_submit||!(node.tag=="a"||node.role=="link"){return None;}
    page.structure.result_contexts.get(&node.node_id).map(String::as_str)
}
fn inflected_tokens(s:&str)->HashSet<String>{
    tokens(s).into_iter().map(|w|if w.len()>=5&&w.ends_with('s'){w[..w.len()-1].to_owned()}else{w}).collect()
}
/// Only an original-goal-anchored quoted reference subject gets the stronger
/// result-card scoring. Website names and generic site chrome are not topics.
pub fn reference_result_score(goal:&str,objective:&str,page:&DomSnapshot,node:&DomNodeSummary)->Option<i32>{
    if !super::deliberation::read_only(goal)||node.is_sensitive||node.is_submit{return None;}
    let (_,rest)=objective.split_once('\'')?;
    let (subject,_)=rest.split_once('\'')?;
    if !objective.to_ascii_lowercase().starts_with("search within ")||subject.len()>80||!goal.to_ascii_lowercase().contains(&subject.to_ascii_lowercase()){return None;}
    let wanted=inflected_tokens(subject);
    if !(2..=5).contains(&wanted.len()){return None;}
    let origin=url::Url::parse(&page.origin).ok()?;
    // Strict result ranking begins on observed search pages, not on a
    // documentation homepage where the user still needs to find a search box.
    let result_page=super::deliberation::search_listing(page)||!page.structure.result_contexts.is_empty()
        ||origin.path_segments().is_some_and(|mut s|s.any(|p|matches!(p,"search"|"search.html"|"results"|"search-results")))
        ||origin.query_pairs().any(|(k,_)|k=="q");
    if !result_page{return None;}
    // An ineligible result receives zero, never broad original-goal fallback.
    if !(node.tag=="a"||node.role=="link"){return Some(0);}
    let Some(href)=node.href.as_deref().and_then(|u|url::Url::parse(u).ok())else{return Some(0);};
    if href.scheme()!="https"||href.origin()!=origin.origin()||!href.username().is_empty()||href.password().is_some(){return Some(0);}
    if href.path()==origin.path() && href.fragment()==origin.fragment(){return Some(0);}
    let snippet=result_context(page,node).unwrap_or_default();
    let identity=format!("{} {} {}",node.label,href.path(),href.fragment().unwrap_or_default());
    let identity_tokens=inflected_tokens(&identity);
    let snippet_tokens=inflected_tokens(snippet);
    let identity_hits=wanted.intersection(&identity_tokens).count();
    let context_hits=wanted.intersection(&snippet_tokens).count();
    let lower=identity.to_ascii_lowercase();
    let release=["whatsnew","what's new","what?s new","release notes","changelog","release-notes"].iter().any(|s|lower.contains(s));
    let release_requested=["what's new","what?s new","release notes","changelog"].iter().any(|s|subject.to_ascii_lowercase().contains(s));
    if release&&!release_requested{return Some(0);}
    let reference=["/tutorial/","/reference/","/guide/","/manual/","/library/"].iter().any(|s|lower.contains(s));
    let exact_title=inflected_tokens(&node.label)==wanted;
    let exact_section=href.fragment().is_some_and(|part|inflected_tokens(part)==wanted);
    // Full visible identity is sufficient even if async snippets have not
    // arrived. Snippet-only matches must belong to a reference-like link.
    // Neither is factual evidence or an authorization to navigate.
    if identity_hits!=wanted.len()&&!(reference&&wanted.iter().all(|w|identity_tokens.contains(w)||snippet_tokens.contains(w))){return Some(0);}
    Some(100+identity_hits as i32*12+context_hits as i32*8+if reference{35}else{0}+if exact_section{65}else if exact_title{50}else{0})
}
pub fn rank_for_stage(page:&DomSnapshot,goal:&str,objective:&str,limit:usize)->Vec<DomNodeSummary>{
    let focused=stage_focus(goal,objective);
    let mut ranked=rank(page,goal,page.interactive_nodes.len());
    if focused.is_empty(){ranked.truncate(limit);return ranked;}
    let priority=|n:&DomNodeSummary|{
        let label=tokens(&n.label);
        let exact=label.intersection(&focused).count();
        let path=n.href.as_deref().and_then(|v|url::Url::parse(v).ok()).map(|u|tokens(u.path())).unwrap_or_default();
        let matching=path.intersection(&focused).count();
        if n.is_sensitive||n.is_submit{0}else{match reference_result_score(goal,objective,page,n){Some(score)=>score as usize,None=>exact*3+matching}}
    };
    ranked.sort_by_key(|n|std::cmp::Reverse(priority(n)));
    ranked.truncate(limit);ranked
}
/// An unrelated page change is not necessarily task progress. This advisory
/// signal is scoped to read-only model navigation, never a policy decision.
pub fn navigation_relevance(goal:&str,objective:&str,page:&DomSnapshot)->usize{
    let original=objective_words(goal);
    let focus=stage_focus(goal,objective);
    let terms=if focus.is_empty(){&original}else{&focus};
    let path=url::Url::parse(&page.origin).ok().map(|u|u.path().to_string()).unwrap_or_default();
    let identity=tokens(&format!("{} {}",page.title,path));
    terms.intersection(&identity).count()
}
pub fn visual_matches(page:&DomSnapshot,hint:&str)->Vec<String>{
    let text=norm(hint);
    let mut labels=HashSet::new();
    page.interactive_nodes.iter().filter(|n|!n.is_sensitive&&n.bbox.as_ref().is_some_and(|b|b.in_viewport))
        .filter_map(|n|{
            let label=norm(&n.label);
            if label.chars().count()<4||label.len()>100||!text.contains(&label)||!labels.insert(label){return None;}
            Some(n.label.clone())
        }).take(6).collect()
}
/// Content terms from the original objective, not generic site chrome.
pub fn objective_words(goal:&str)->HashSet<String>{
    let s=goal.split_whitespace().filter(|w|!w.contains("://")).collect::<Vec<_>>().join(" ");
    tokens(&s).into_iter().filter(|w|w.len()>=3&&!["the","and","for","from","with","this","that","using","find","search","research","compare","report","open","read","explain","cite","source","sources","page","website","official","documentation","starting","locate","observed","evidence","each","both","their","correct","reference"].contains(&w.as_str())).collect()
}
pub fn relevance(goal:&str,text:&str)->usize{
    let wanted=objective_words(goal);
    let found=tokens(text);
    wanted.intersection(&found).count()
}
pub fn relevant_link(goal:&str,page:&DomSnapshot,target:&str)->bool{
    let Some(u)=url::Url::parse(target).ok()else{return false};
    page.interactive_nodes.iter().any(|n|!n.is_sensitive&&!n.is_submit&&
        n.href.as_ref().and_then(|h|url::Url::parse(h).ok()).as_ref()==Some(&u)&&
        relevance(goal,&format!("{} {}",n.label,u.path().replace(['-','_','/']," ")))>0)
}
/// Required sources constitute a run-local, observation-backed checklist.
#[derive(Default)]
pub struct ObjectiveLedger{required:Vec<url::Url>,observed:HashSet<String>,attempts:HashMap<String,u8>}
impl ObjectiveLedger{
    pub fn new(goal:&str)->Self{Self{required:super::deliberation::explicit_research_sources(goal),..Self::default()}}
    pub fn observe(&mut self,evidence:&[super::orchestrator::SourceEvidence]){
        self.observed=self.required.iter().filter(|u|super::deliberation::source_observed(u,evidence)).map(|u|u.to_string()).collect();
    }
    pub fn next(&self,origin:&str)->Option<String>{
        self.required.iter().map(|u|u.to_string()).find(|u|u!=origin&&!self.observed.contains(u)&&self.attempts.get(u).copied().unwrap_or(0)<2)
    }
    pub fn attempted(&mut self,url:&str){let count=self.attempts.entry(url.into()).or_default();*count=count.saturating_add(1);}
    pub fn permitted_destination(&self,target:&str)->bool{
        url::Url::parse(target).ok().is_some_and(|u|self.required.contains(&u))
    }
    pub fn counts(&self)->(usize,usize){(self.observed.len(),self.required.len())}
    pub fn active(&self)->bool{!self.required.is_empty()}
    pub fn complete(&self)->bool{self.active()&&self.observed.len()==self.required.len()}
    pub fn hint(&self)->String{format!("Explicit source objectives: {}/{} observed; unfinished source objectives: {}. Do not substitute unrelated pages for missing source evidence.",self.observed.len(),self.required.len(),self.required.len().saturating_sub(self.observed.len()))}
}
fn identity(n:&DomNodeSummary)->String{
    format!("{:?}|{}|{}|{}|{}",kind(n),n.tag,n.role,norm(&n.label),n.href.as_deref().unwrap_or(""))
}
fn state(page:&DomSnapshot,stage:usize)->u64{
    let mut h=std::collections::hash_map::DefaultHasher::new();
    stage.hash(&mut h);page.origin.hash(&mut h);page.title.hash(&mut h);
    page.text_excerpt.starts_with("Active dialog:").hash(&mut h);
    // Include bounded public page content in the state, so a same-URL SPA
    // result change does not look identical to its previous form. No content
    // or typed value is persisted: only a run-local digest is retained.
    norm(&page.text_excerpt.chars().take(1800).collect::<String>()).hash(&mut h);
    // Ignore DOM IDs and cosmetic ordering. Preserve meaningful field state.
    let mut controls:Vec<_>=page.interactive_nodes.iter().filter(|n|!n.is_sensitive&&
        (n.bbox.as_ref().map_or(true,|b|b.in_viewport)||matches!(kind(n),Kind::Input|Kind::Choice|Kind::Calendar)))
        .map(|n|format!("{}|{:?}|{:?}|{:?}",identity(n),n.search_state,n.checked,n.options)).collect();
    controls.sort();controls.dedup();controls.hash(&mut h);h.finish()
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Attempt { state:u64, kind:&'static str, target:String, key:Option<String> }
impl Attempt{
    fn from(action:&BrowserAction,page:&DomSnapshot,stage:usize)->Option<Self>{
        let (kind,id,key)=match action{
            BrowserAction::Click{node_id,..}=>("click",node_id,None),
            BrowserAction::PressKey{node_id,key}=>("press_key",node_id,Some(key.clone())),
            BrowserAction::SelectOption{node_id,option_label}=>("select_option",node_id,Some(norm(option_label))),
            BrowserAction::SetChecked{node_id,checked,..}=>("set_checked",node_id,Some(checked.to_string())),
            // Text retries may correct a value; existing exact-action guard
            // handles duplicate text without persisting user input.
            _=>return None
        };
        let n=page.interactive_nodes.iter().find(|n|n.node_id==*id)?;
        Some(Self{state:state(page,stage),kind,target:identity(n),key})
    }
}
/// Run-local exploration budget. Only observed document transitions are
/// recorded. Consecutive observations of the same URL are not new visits.
#[derive(Default)]
pub struct RouteLedger {
    stage:Option<usize>,
    current:Option<u64>,
    visits:HashMap<u64,u8>,
    failed:HashSet<(u64,u64)>,
}
fn route_digest(raw:&str)->Option<u64>{
    let mut u=url::Url::parse(raw).ok()?;
    if !matches!(u.scheme(),"http"|"https")||u.host_str().is_none(){return None}
    u.set_fragment(None);
    let mut h=std::collections::hash_map::DefaultHasher::new();
    u.as_str().hash(&mut h);Some(h.finish())
}
impl RouteLedger{
    pub fn observe(&mut self,stage:usize,origin:&str){
        if self.stage!=Some(stage){
            self.stage=Some(stage);self.current=None;self.visits.clear();self.failed.clear();
        }
        if let Some(id)=route_digest(origin){
            if self.current!=Some(id){
                self.current=Some(id);
                let count=self.visits.entry(id).or_default();*count=count.saturating_add(1);
            }
        }
    }
    pub fn allowed(&self,target:&str)->bool{
        let Some(id)=route_digest(target) else{return false};
        self.current!=Some(id)&&self.visits.get(&id).copied().unwrap_or(0)<2&&
            !self.current.is_some_and(|from|self.failed.contains(&(from,id)))
    }
    pub fn failed_transition(&mut self,from:&str,target:&str){
        if let (Some(a),Some(b))=(route_digest(from),route_digest(target)){
            if self.failed.len()<64{self.failed.insert((a,b));}
        }
    }
    pub fn filter(&self,candidates:Vec<String>)->Vec<String>{
        candidates.into_iter().filter(|url|self.allowed(url)).collect()
    }
}
#[derive(Default)]
pub struct RunCore{
    current:Option<u64>,revision:u32,stalls:u8,failed:VecDeque<Attempt>,
    replanned:HashSet<u64>,
}
impl RunCore{
    pub fn observe(&mut self,page:&DomSnapshot,stage:usize)->bool{
        let now=state(page,stage);
        let changed=self.current!=Some(now);
        if changed{self.current=Some(now);self.revision+=1;}
        changed
    }
    pub fn prepare(&self,action:&BrowserAction,page:&DomSnapshot,stage:usize)->Option<Attempt>{
        Attempt::from(action,page,stage)
    }
    pub fn record(&mut self,attempt:Option<Attempt>,progress:bool){
        if progress{self.stalls=0;return}
        self.stalls=self.stalls.saturating_add(1);
        if let Some(a)=attempt{
            if !self.failed.contains(&a){self.failed.push_back(a);}
            if self.failed.len()>32{self.failed.pop_front();}
        }
    }
    pub fn failed_before(&self,action:&BrowserAction,page:&DomSnapshot,stage:usize)->bool{
        self.prepare(action,page,stage).is_some_and(|a|self.failed.contains(&a))
    }
    pub fn stalled(&self)->bool{self.stalls>0}
    pub fn escalate(&self)->bool{self.stalls>=2}
    // A different observed state or a different unfinished stage can recover
    // again. An identical stalled state cannot consume another replan.
    pub fn can_replan(&self,page:&DomSnapshot,stage:usize,remaining_steps:u32)->bool{
        self.can_replan_with_goal_signal(page,stage,remaining_steps,false)
    }
    /// A native requirement plateau may justify replanning even if changing
    /// page chrome repeatedly caused action-level stalls to reset. Both
    /// signals share the existing per-state replan budget and permissions.
    pub fn can_replan_with_goal_signal(&self,page:&DomSnapshot,stage:usize,
        remaining_steps:u32,goal_plateau:bool)->bool{
        (self.escalate()||goal_plateau)&&remaining_steps>=4
            &&!self.replanned.contains(&state(page,stage))
    }
    pub fn mark_replanned(&mut self,page:&DomSnapshot,stage:usize){
        self.replanned.insert(state(page,stage));
    }
    pub fn blocked(&self,page:&DomSnapshot,stage:usize)->Vec<Value>{
        let current=state(page,stage);
        self.failed.iter().filter(|a|a.state==current).flat_map(|a|
            page.interactive_nodes.iter().filter(move |n|identity(n)==a.target)
                .map(move |n|json!({"type":a.kind,"node_id":n.node_id,"key":a.key}))
        ).take(24).collect()
    }
    pub fn hint(&self,page:&DomSnapshot,stage:usize,stage_count:usize)->String{
        let options=page.interactive_nodes.iter().filter(|n|n.role=="option").count();
        let fields=page.interactive_nodes.iter().filter(|n|matches!(kind(n),Kind::Input|Kind::Calendar|Kind::Editor)&&!n.is_sensitive).count();
        let empty=page.interactive_nodes.iter().filter(|n|!n.is_sensitive&&n.search_state.as_deref()==Some("empty")).count();
        let filled=page.interactive_nodes.iter().filter(|n|!n.is_sensitive&&n.search_state.as_deref()==Some("filled")).count();
        let blocked=page.interactive_nodes.iter().filter(|n|n.search_state.as_deref()==Some("blocked_submit")).count();
        format!("Stage {}/{}; observation revision {}; consecutive unproductive attempts {}; {} editable/date controls ({} empty, {} filled); {} options; {} blocked submits. Filled text is not proof of an autocomplete selection. Re-evaluate remaining objective; resolve any visible option list first. Acknowledgement is not proof of completion.",stage+1,stage_count,self.revision,self.stalls,fields,empty,filled,options,blocked)
    }
}
#[cfg(test)]
mod tests{
 use super::*;
 use crate::agent::dom_extractor::BoundingBox;
 fn n(id:&str,tag:&str,role:&str,label:&str)->DomNodeSummary{
  DomNodeSummary{node_id:id.into(),tag:tag.into(),role:role.into(),label:label.into(),options:vec![],checked:None,search_state:None,href:None,is_submit:false,is_sensitive:false,bbox:Some(BoundingBox{x:1.,y:1.,width:200.,height:40.,in_viewport:true})}
 }
 fn page(nodes:Vec<DomNodeSummary>)->DomSnapshot{DomSnapshot{structure: Default::default(), origin:"https://example.org/".into(),title:"Test".into(),text_excerpt:"A public search form".into(),interactive_nodes:nodes}}
 #[test]fn checklist_tracks_three_explicit_sources_and_bounded_recovery(){
  let g="Research and compare three libraries using https://one.example/docs https://two.example/docs https://three.example/docs . Cite each source.";
  let mut ledger=ObjectiveLedger::new(g);assert!(ledger.active());assert!(!ledger.complete());
  let evidence=|url:&str|super::super::orchestrator::SourceEvidence{url:url.into(),title:"Library guide".into(),excerpt:"The library documentation contains a detailed description of the feature and relevant limitations. ".repeat(2)};
  let mut rows=vec![evidence("https://one.example/docs")];ledger.observe(&rows);
  let next=ledger.next("https://one.example/docs").unwrap();assert_eq!(next,"https://two.example/docs");
  ledger.attempted(&next);ledger.attempted(&next);
  assert_eq!(ledger.next("https://one.example/docs").unwrap(),"https://three.example/docs");
  rows.push(evidence(&next));rows.push(evidence("https://three.example/docs"));ledger.observe(&rows);assert!(ledger.complete());
 }
 #[test]fn research_ranking_prefers_target_over_generic_site_chrome(){
  let mut unrelated=n("pricing","a","link","Pricing");unrelated.href=Some("https://example.org/pricing".into());
  let mut target=n("docs","a","link","SQL INSERT");target.href=Some("https://example.org/sql-insert.html".into());
  let p=page(vec![unrelated,target]);let g="Find the SQL INSERT command and report its syntax";
  assert_eq!(rank(&p,g,2)[0].node_id,"docs");
  assert!(relevant_link(g,&p,"https://example.org/sql-insert.html"));
  assert!(!relevant_link(g,&p,"https://example.org/pricing"));
 }
 #[test]fn reference_result_context_ranks_reference_over_release_notes(){
  let mut release=n("news","a","link","What is new in Rust");release.href=Some("https://example.org/whatsnew/1.html".into());
  let mut reference=n("guide","a","link","Data model");reference.href=Some("https://example.org/tutorial/model.html".into());
  let mut p=page(vec![release,reference]);
  p.structure.result_contexts.insert("news".into(),"Pattern matching was introduced in this release.".into());
  p.structure.result_contexts.insert("guide".into(),"Pattern matching selects a branch based on a value.".into());
  let g="Find the pattern matching reference in the official Rust documentation";
  let stage="Search within the Rust docs for 'pattern matching' reference section";
  assert_eq!(rank_for_stage(&p,g,stage,2)[0].node_id,"guide");
  assert!(reference_result_score(g,stage,&p,&p.interactive_nodes[1]).unwrap()>reference_result_score(g,stage,&p,&p.interactive_nodes[0]).unwrap());
  assert!(reference_result_score(g,"Search within Rust docs for 'account credentials' reference section",&p,&p.interactive_nodes[1]).is_none());
  p.interactive_nodes[1].is_sensitive=true;
  assert!(result_context(&p,&p.interactive_nodes[1]).is_none());
 }
 #[test]fn reference_title_without_snippet_beats_generic_and_wrong_source(){
  let mut exact=n("exact","a","link","Pattern matching");exact.href=Some("https://example.org/tutorial/model.html".into());
  let mut release=n("release","a","link","Pattern matching release notes");release.href=Some("https://example.org/whatsnew/latest.html".into());
  let mut wrong=n("wrong","a","link","Pattern matching");wrong.href=Some("https://other.example/tutorial/model.html".into());
  let mut home=n("home","a","link","Pattern matching");home.href=Some("https://example.org/search.html".into());
  let mut p=page(vec![release,wrong,home,exact]);p.origin="https://example.org/search.html?q=pattern".into();
  let g="Find the pattern matching reference in the official Rust documentation";
  let stage="Search within the Rust docs for 'pattern matching' reference section";
  assert_eq!(rank_for_stage(&p,g,stage,4)[0].node_id,"exact");
  for node in &p.interactive_nodes[..3]{assert_eq!(reference_result_score(g,stage,&p,node),Some(0));}
  assert!(reference_result_score(g,stage,&p,&p.interactive_nodes[3]).unwrap()>=100);
  p.origin="https://example.org/".into();assert!(reference_result_score(g,stage,&p,&p.interactive_nodes[3]).is_none());
 }
 #[test]fn exact_reference_section_beats_nested_and_generic_results(){
  let mut broad=n("broad","a","link","Data model");broad.href=Some("https://example.org/tutorial/model.html".into());
  let mut nested=n("nested","a","link","Nested pattern matching");nested.href=Some("https://example.org/tutorial/model.html#nested-pattern-matching".into());
  let mut exact=n("exact","a","link","Pattern matching");exact.href=Some("https://example.org/tutorial/model.html#pattern-matching".into());
  let mut p=page(vec![nested,broad,exact]);
  for id in ["broad","nested","exact"]{p.structure.result_contexts.insert(id.into(),"Pattern matching selects a branch based on a value.".into());}
  let g="Find the pattern matching reference in the official Rust documentation";
  let stage="Search within the Rust docs for 'pattern matching' reference section";
  assert_eq!(rank_for_stage(&p,g,stage,3)[0].node_id,"exact");
 }
 #[test]fn active_stage_prioritizes_its_relevant_control_and_navigation(){
  let mut first=n("first","a","link","First installation guide");first.href=Some("https://example.org/install".into());
  let mut second=n("second","a","link","Second compatibility reference");second.href=Some("https://example.org/compatibility".into());
  let p=page(vec![first,second]);
  let goal="Compare installation and compatibility reference information";
  assert_eq!(rank_for_stage(&p,goal,"Read compatibility reference",2)[0].node_id,"second");
  let mut unrelated=p.clone();unrelated.title="Account help".into();
  assert_eq!(navigation_relevance(goal,"Read compatibility reference",&unrelated),0);
  unrelated.title="Compatibility reference".into();
  assert!(navigation_relevance(goal,"Read compatibility reference",&unrelated)>0);
 }
 #[test]fn route_ledger_bounds_revisits_and_failed_transitions_without_blocking_new_pages(){
  let mut ledger=RouteLedger::default();
  let a="https://example.org/search";let b="https://example.org/help";
  ledger.observe(0,a);ledger.observe(0,a);
  assert!(!ledger.allowed(a));assert!(ledger.allowed(b));
  ledger.observe(0,b);assert!(ledger.allowed(a));
  ledger.observe(0,a);ledger.observe(0,b);assert!(!ledger.allowed(a));
  ledger.failed_transition(b,"https://example.org/failed");
  assert!(!ledger.allowed("https://example.org/failed"));
  assert!(ledger.allowed("https://example.org/new-result"));
  ledger.observe(1,b);assert!(ledger.allowed(a));
  assert!(ledger.allowed("https://example.org/failed"));
 }
 #[test]fn relevant_fields_survive_noisy_toolbar_on_unfamiliar_sites(){
  for (goal,a,b) in [("Find trains from Bengaluru to Delhi","From","To"),("Search hotels from London for a date","Location","Departure date"),("Fill the event registration form","Name","Event")]{
    let mut nodes=(0..100).map(|i|n(&format!("a{i}"),"a","link","Company help information")).collect::<Vec<_>>();
    nodes.extend([n("f1","input","textbox",a),n("f2","input","combobox",b)]);
    let ranked=rank(&page(nodes),goal,24);
    assert!(ranked.iter().take(5).any(|x|x.node_id=="f1"));
    assert!(ranked.iter().take(5).any(|x|x.node_id=="f2"));
  }
 }
 #[test]fn same_url_content_transition_is_a_new_observation(){
  let mut p=page(vec![n("search","button","button","Search")]);
  let mut c=RunCore::default();assert!(c.observe(&p,0));
  let a=BrowserAction::Click{node_id:"search".into(),element_label:"Search".into(),is_submit:false};
  c.record(c.prepare(&a,&p,0),false);assert_eq!(c.blocked(&p,0).len(),1);
  p.text_excerpt="Results for the selected term: a public guide is now displayed.".into();
  assert!(c.observe(&p,0));assert!(c.blocked(&p,0).is_empty());
 }
 #[test]fn failed_select_value_does_not_blacklist_other_values(){
  let mut p=page(vec![n("old","select","combobox","Category")]);
  p.interactive_nodes[0].options=vec!["Books".into(),"Maps".into()];
  let mut c=RunCore::default();
  let a=BrowserAction::SelectOption{node_id:"old".into(),option_label:"Books".into()};
  c.record(c.prepare(&a,&p,0),false);
  p.interactive_nodes[0].node_id="new".into();
  assert_eq!(c.blocked(&p,0),vec![json!({"type":"select_option","node_id":"new","key":"books"})]);
 }
 #[test]fn failed_strategy_tracks_semantic_target_across_rerender_and_clears_on_progress(){
  let mut p=page(vec![n("old","button","button","Open chooser")]);
  let mut c=RunCore::default();assert!(c.observe(&p,0));
  let act=BrowserAction::PressKey{node_id:"old".into(),key:"Escape".into()};
  c.record(c.prepare(&act,&p,0),false);assert!(c.stalled());
  p.interactive_nodes[0].node_id="new".into();assert!(!c.observe(&p,0));
  assert_eq!(c.blocked(&p,0)[0]["node_id"],"new");
  c.record(None,false);assert!(c.escalate());
  p.interactive_nodes.push(n("opt","div","option","Option A"));assert!(c.observe(&p,0));
  assert!(c.blocked(&p,0).is_empty());c.record(None,true);assert!(!c.stalled());
  assert!(c.blocked(&p,1).is_empty());
 }
}

#[cfg(test)]
mod adaptive_replan_budget_tests{
    use super::*;
    #[test]
    fn adaptive_replans_are_state_scoped_not_fixed_per_run(){
        let mut r=RunCore::default();
        let mut p=DomSnapshot{origin:"https://example.org/".into(),title:"Search".into(),text_excerpt:"Public results".into(),interactive_nodes:vec![],structure:Default::default()};
        r.record(None,false);r.record(None,false);
        for i in 0..6{
            p.origin=format!("https://example.org/result/{i}");
            assert!(r.can_replan(&p,0,12));
            r.mark_replanned(&p,0);
            assert!(!r.can_replan(&p,0,12));
        }
        assert!(r.can_replan(&p,1,12));
        assert!(!r.can_replan(&p,1,3));
        r.record(None,true);
        assert!(!r.can_replan(&p,1,12));
    }
}
