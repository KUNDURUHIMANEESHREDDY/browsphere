//! Single native stage scheduler with an explicitly opt-in debug LangGraph backend.
//! No external process in a release build or private/child workflow. Only graph
//! metadata is serialized; no goal, page content, credentials, or actions.
use super::adaptive_graph::WorkflowGraph;
use anyhow::Result;
use tokio_util::sync::CancellationToken;

#[cfg(any(debug_assertions,test))]
fn checked_node(graph:&WorkflowGraph,reply:&serde_json::Value)->Result<usize>{
    use anyhow::ensure;
    let fields=reply.as_object().ok_or_else(||anyhow::anyhow!("Invalid upstream scheduler reply"))?;
    ensure!(fields.len()==4&&reply["revision"].as_u64()==Some(graph.revision as u64)&&reply["kind"]=="start"&&reply["task_verified"]==false,"Invalid or stale upstream stage proposal");
    let selected=reply["node_id"].as_u64().and_then(|n|usize::try_from(n).ok()).ok_or_else(||anyhow::anyhow!("Invalid upstream node"))?;
    use super::adaptive_graph::State;
    ensure!(!graph.nodes.iter().any(|n|matches!(n.state,State::Active|State::Failed|State::Blocked|State::Cancelled)),"Graph is not eligible for a serial stage start");
    let ready=graph.ready();
    ensure!(ready.as_slice()==[selected],"Upstream stage must be the unique runnable node");
    Ok(selected)
}

#[cfg(debug_assertions)]
async fn upstream(graph:&WorkflowGraph,python:std::ffi::OsString,cancel:&CancellationToken)->Result<usize>{
    use anyhow::{Context,ensure};
    use std::process::Stdio;
    use tokio::io::{AsyncReadExt,AsyncWriteExt};
    graph.validate()?;
    let python=std::path::PathBuf::from(python);
    ensure!(python.is_absolute()&&python.is_file(),"Development scheduler requires an explicit trusted Python executable");
    let script=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../integrations/langgraph-receipts/runtime_cli.py");
    ensure!(script.is_file(),"Development scheduler script missing");
    let input=serde_json::to_vec(graph)?;
    ensure!(input.len()<=32768,"Native graph metadata exceeds scheduler limit");
    let mut cmd=tokio::process::Command::new(python);
    cmd.arg("-I").arg("-B").arg(script).env_clear().env("LANGSMITH_TRACING","false").env("LANGCHAIN_TRACING_V2","false")
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
    for k in ["SystemRoot","WINDIR","TEMP","TMP"]{if let Some(v)=std::env::var_os(k){cmd.env(k,v);}}
    let work=async move{
        let mut child=cmd.spawn().context("Cannot start development scheduler")?;
        let mut stdin=child.stdin.take().context("Scheduler stdin missing")?;
        stdin.write_all(&input).await?;drop(stdin);
        let mut output=Vec::new();
        child.stdout.take().context("Scheduler stdout missing")?.take(4097).read_to_end(&mut output).await?;
        ensure!(output.len()<=4096,"Scheduler response too large");
        ensure!(child.wait().await?.success(),"Upstream scheduler failed");
        let reply=serde_json::from_slice(&output)?;
        checked_node(graph,&reply)
    };
    tokio::select!{
        _=cancel.cancelled()=>anyhow::bail!("Stage scheduling cancelled"),
        r=tokio::time::timeout(std::time::Duration::from_secs(5),work)=>r.context("Upstream scheduler timed out")?,
    }
}

/// A task-scoped worker. One import/compile of the upstream graphs per run;
/// no server port, shared session, credentials or raw browser data.
#[cfg(debug_assertions)]
struct Worker {
    child:tokio::process::Child,
    input:tokio::process::ChildStdin,
    output:tokio::io::BufReader<tokio::process::ChildStdout>,
    next:u32,
}
#[cfg(debug_assertions)]
impl Worker {
    fn new(python:&std::ffi::OsStr)->Result<Self>{
        use anyhow::{ensure,Context};
        use std::process::Stdio;
        let python=std::path::PathBuf::from(python);
        ensure!(python.is_absolute()&&python.is_file(),"Explicit trusted Python executable required");
        let script=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../integrations/langgraph-receipts/worker.py");
        ensure!(script.is_file(),"Development LangGraph worker missing");
        let mut cmd=tokio::process::Command::new(python);
        cmd.arg("-I").arg("-B").arg(script).env_clear().env("LANGSMITH_TRACING","false").env("LANGCHAIN_TRACING_V2","false")
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
        for k in ["SystemRoot","WINDIR","TEMP","TMP"]{if let Some(v)=std::env::var_os(k){cmd.env(k,v);}}
        let mut child=cmd.spawn().context("Cannot start LangGraph worker")?;
        let input=child.stdin.take().context("Missing worker input")?;
        let output=tokio::io::BufReader::new(child.stdout.take().context("Missing worker output")?);
        Ok(Self{child,input,output,next:1})
    }
    async fn request(&mut self,op:&str,payload:serde_json::Value,cancel:&CancellationToken)->Result<serde_json::Value>{
        use anyhow::{ensure,Context};
        use tokio::io::{AsyncReadExt,AsyncBufReadExt,AsyncWriteExt};
        ensure!(self.next<=128&&self.child.try_wait()?.is_none(),"Worker request budget exhausted or worker exited");
        let id=self.next;
        let mut input=serde_json::to_vec(&serde_json::json!({"id":id,"op":op,"payload":payload}))?;
        ensure!(input.len()<=32768,"Worker request too large");input.push(b'\n');
        let work=async{
            self.input.write_all(&input).await?;self.input.flush().await?;
            let mut output=Vec::new();
            (&mut self.output).take(4097).read_until(b'\n',&mut output).await?;
            ensure!(output.len()<=4096&&output.last()==Some(&b'\n'),"Invalid worker response framing");
            let result:serde_json::Value=serde_json::from_slice(&output)?;
            ensure!(result.as_object().is_some_and(|o|o.len()==2)&&result["id"].as_u64()==Some(id as u64),"Stale worker response");
            result.get("result").cloned().context("Missing worker result")
        };
        let result=tokio::select!{_=cancel.cancelled()=>anyhow::bail!("Stage scheduling cancelled"),r=tokio::time::timeout(std::time::Duration::from_secs(5),work)=>r.context("LangGraph worker timed out")?}?;
        self.next+=1;Ok(result)
    }
}

pub struct Session{
    #[cfg(debug_assertions)] python:Option<std::ffi::OsString>,
    #[cfg(debug_assertions)] worker:Option<Worker>,
}
impl Session{
    pub fn new(eligible:bool)->Self{
        let _=eligible;
        Self{
            #[cfg(debug_assertions)] python:eligible.then(||std::env::var_os("LUCIA_DEV_LANGGRAPH_PYTHON")).flatten(),
            #[cfg(debug_assertions)] worker:None,
        }
    }
    pub fn enabled(&self)->bool{
        #[cfg(debug_assertions)] {self.python.is_some()}
        #[cfg(not(debug_assertions))] {false}
    }
    #[cfg(debug_assertions)]
    async fn request(&mut self,op:&str,payload:serde_json::Value,cancel:&CancellationToken)->Result<serde_json::Value>{
        if self.worker.is_none(){self.worker=Some(Worker::new(self.python.as_deref().ok_or_else(||anyhow::anyhow!("Worker disabled"))?)?);}
        let result=self.worker.as_mut().expect("worker initialized").request(op,payload,cancel).await;
        if result.is_err(){self.worker.take();} // kill failed/timed-out process; no stale response can be reused
        result
    }
    pub async fn start(&mut self,graph:&mut WorkflowGraph,expected:usize,cancel:&CancellationToken)->Result<bool>{
        #[cfg(debug_assertions)]
        if self.enabled(){
            graph.validate()?;
            let reply=self.request("schedule",serde_json::to_value(&*graph)?,cancel).await?;
            let selected=checked_node(graph,&reply)?;
            anyhow::ensure!(selected==expected,"Upstream stage conflicts with host specialist mapping");
            graph.start(selected)?;return Ok(true);
        }
        let _=cancel;graph.start(expected)?;Ok(false)
    }
    pub async fn tactic(&mut self,revision:u32,page:super::page_understanding::PageKind,choices:&[&str],cancel:&CancellationToken)->Result<Option<String>>{
        #[cfg(debug_assertions)]
        if self.enabled(){
            let reply=self.request("tactic",serde_json::json!({"revision":revision,"page_kind":page,"choices":choices}),cancel).await?;
            anyhow::ensure!(reply.as_object().is_some_and(|o|o.len()==3)&&reply["revision"].as_u64()==Some(revision as u64)&&reply["task_verified"]==false,"Invalid upstream tactic reply");
            if reply["tactic"].is_null(){return Ok(None);}
            let tactic=reply["tactic"].as_str().ok_or_else(||anyhow::anyhow!("Invalid tactic type"))?;
            anyhow::ensure!(choices.contains(&tactic),"Upstream tactic not in native candidate set");
            return Ok(Some(tactic.to_owned()));
        }
        let _=(revision,page,choices,cancel);Ok(None)
    }
}

/// The chosen ready node is committed once through the native graph. The
/// upstream adapter cannot dispatch actions or write completion receipts.
pub async fn start(graph:&mut WorkflowGraph,expected:usize,eligible:bool,cancel:&CancellationToken)->Result<bool>{
    #[cfg(debug_assertions)]
    if eligible {
        if let Some(python)=std::env::var_os("LUCIA_DEV_LANGGRAPH_PYTHON"){
            // Upstream selects from the graph alone. The expected ID guards the
            // host specialist mapping, not the upstream routing input.
            let selected=upstream(graph,python,cancel).await?;
            anyhow::ensure!(selected==expected,"Upstream stage conflicts with host specialist mapping");
            graph.start(selected)?;
            return Ok(true);
        }
    }
    let _=(eligible,cancel);
    graph.start(expected)?;
    Ok(false)
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::agent::adaptive_graph::{Kind,Receipt};
    use serde_json::json;
    #[cfg(debug_assertions)]
    #[tokio::test]
    #[ignore = "requires explicitly trusted local Python with pinned LangGraph"]
    async fn actual_langgraph_stage_start_and_resume(){
        let python=std::env::var_os("LUCIA_DEV_LANGGRAPH_PYTHON").expect("Set explicit trusted Python executable");
        let mut g=WorkflowGraph::chain(&[Kind::Browser,Kind::Verification]).unwrap();
        let cancel=CancellationToken::new();
        let id=upstream(&g,python.clone(),&cancel).await.unwrap();g.start(id).unwrap();
        g.complete(0,Receipt::StageGate).unwrap();
        let id=upstream(&g,python,&cancel).await.unwrap();g.start(id).unwrap();
        assert_eq!(g.completed(),1);assert!(!g.is_complete());
    }
    #[cfg(debug_assertions)]
    #[tokio::test]
    #[ignore = "requires explicitly trusted local Python with pinned LangGraph"]
    async fn actual_langgraph_routes_recovery_receipts(){
        let python=std::env::var_os("LUCIA_DEV_LANGGRAPH_PYTHON").expect("Set trusted Python executable");
        let mut g=WorkflowGraph::chain(&[Kind::Browser,Kind::Browser,Kind::Verification]).unwrap();
        let cancel=CancellationToken::new();g.start(0).unwrap();g.complete(0,Receipt::StageGate).unwrap();g.start(1).unwrap();
        let ids=g.amend_recovery(1,&[(Kind::Observation,vec![]),(Kind::Recovery,vec![0])]).unwrap();
        let id=upstream(&g,python.clone(),&cancel).await.unwrap();assert_eq!(id,ids[0]);g.start(id).unwrap();g.complete(id,Receipt::NativeObservation).unwrap();
        let id=upstream(&g,python.clone(),&cancel).await.unwrap();assert_eq!(id,ids[1]);g.start(id).unwrap();g.complete(id,Receipt::ObservedProgress).unwrap();
        let id=upstream(&g,python,&cancel).await.unwrap();assert_eq!(id,1);g.start(id).unwrap();
        assert_eq!(g.nodes[0].receipt,Some(Receipt::StageGate));assert_eq!(g.nodes[1].attempts,2);assert!(!g.is_complete());
    }
    #[cfg(debug_assertions)]
    #[tokio::test]
    #[ignore = "requires explicitly trusted local Python with pinned LangGraph"]
    async fn actual_langgraph_worker_reuses_process_for_tactic_and_recovery(){
        let mut session=Session::new(true);assert!(session.enabled());
        let mut g=WorkflowGraph::chain(&[Kind::Browser,Kind::Verification]).unwrap();
        let cancel=CancellationToken::new();session.start(&mut g,0,&cancel).await.unwrap();
        let pid=session.worker.as_ref().unwrap().child.id();assert!(pid.is_some());
        let tactic=session.tactic(g.revision,crate::agent::page_understanding::PageKind::SearchForm,&["model","page"],&cancel).await.unwrap();
        assert_eq!(tactic.as_deref(),Some("page"));
        let ids=g.amend_recovery(0,&[(Kind::Observation,vec![]),(Kind::Recovery,vec![0])]).unwrap();
        session.start(&mut g,ids[0],&cancel).await.unwrap();g.complete(ids[0],Receipt::NativeObservation).unwrap();
        session.start(&mut g,ids[1],&cancel).await.unwrap();g.complete(ids[1],Receipt::ObservedProgress).unwrap();
        session.start(&mut g,0,&cancel).await.unwrap();
        assert_eq!(session.worker.as_ref().unwrap().child.id(),pid);assert!(!g.is_complete());
    }
    #[test]
    fn rejects_stale_wrong_or_completion_proposals(){
        let mut g=WorkflowGraph::chain(&[Kind::Browser,Kind::Verification]).unwrap();
        let valid=json!({"revision":0,"kind":"start","node_id":0,"task_verified":false});
        assert_eq!(checked_node(&g,&valid).unwrap(),0);
        let mut wrong=valid.clone();wrong["node_id"]=json!(1);assert!(checked_node(&g,&wrong).is_err());
        g.start(0).unwrap();g.complete(0,Receipt::StageGate).unwrap();
        assert!(checked_node(&g,&valid).is_err());
        let mut next=json!({"revision":g.revision,"kind":"start","node_id":1,"task_verified":true});
        assert!(checked_node(&g,&next).is_err());next["task_verified"]=json!(false);
        assert_eq!(checked_node(&g,&next).unwrap(),1);
    }
}
