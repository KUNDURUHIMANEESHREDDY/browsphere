//! Model-independent goal grounding for Lucia's common browser-action lane.
//! This module never grants permission: Rust live DOM binding, policy and
//! independent task verification remain authoritative. It rejects obvious
//! non-progress decisions before dispatch and checks observed effects after.
use super::{action_intelligence, deliberation, dom_extractor::DomSnapshot,
    policy::BrowserAction, semantic_core};
use serde_json::Value;
use std::collections::HashSet;
use url::Url;

/// Keep explicit exclusions out of the positive goal: a term mentioned
/// after "without" is NOT a reason to click a page about that term.
/// Bounded phrase parsing is deliberately conservative: ambiguous natural
/// language remains subject to normal model selection and native policy.
#[derive(Debug)]
struct GoalConstraints {
    positive_goal:String,
    excluded:HashSet<String>,
}
fn normalize_term(raw:&str)->String{
    let word=raw.trim_matches(|c:char|!c.is_alphanumeric())
        .to_ascii_lowercase();
    if word.len()>5 && word.ends_with("ing") {
        return word.trim_end_matches("ing").to_string();
    }
    if word.len()>5 && word.ends_with("ed") {
        return word.trim_end_matches("ed").to_string();
    }
    if word.len()>7 && word.ends_with("ive") {
        return word.trim_end_matches("ive").to_string();
    }
    word
}
fn material_terms(raw:&str)->HashSet<String>{
    raw.split(|c:char|!c.is_alphanumeric())
        .map(normalize_term)
        .filter(|word|word.len()>=3)
        .collect()
}
fn goal_constraints(goal:&str)->GoalConstraints{
    let words=goal.split_whitespace().collect::<Vec<_>>();
    let mut positive=Vec::new();
    let mut excluded=HashSet::new();
    let mut i=0;
    while i<words.len(){
        let word=normalize_term(words[i]);
        let next=words.get(i+1).map(|s|normalize_term(s)).unwrap_or_default();
        let prefix=match (word.as_str(),next.as_str()){
            ("without"|"avoid"|"exclud"|"exclude"|"except"|"never",_)=>1,
            ("don't"|"dont",_)=>1,
            ("do","not")|("instead","of")|("rather","than")=>2,
            ("not","only"|"just")=>0,
            ("not",_)=>1,
            _=>0
        };
        if prefix==0 {
            positive.push(words[i]);
            i+=1;
            continue;
        }
        i+=prefix;
        // End at a new sentence or independent task instruction. Include
        // the next few excluded concepts, not arbitrary trailing task goals.
        let mut taken=0;
        while i<words.len() && taken<6 {
            let raw=words[i];
            let w=normalize_term(raw);
            if matches!(w.as_str(),"but"|"however"|"then"|"while"|"because"|"please"|"also"){
                break;
            }
            if w=="and" && words.get(i+1)
                .map(|s|normalize_term(s))
                .is_some_and(|v|matches!(v.as_str(),"open"|"report"|"explain"|"summarize"|"show"|"give"|"find"|"navigate")){
                break;
            }
            if !matches!(w.as_str(),"and"|"or"|"the"|"a"|"an"|"any"|"of"|"to"|"with"|"for"|"from"|"constantly"|"repeatedly"|"frequently")
                && w.len()>=3 {
                excluded.insert(w);
            }
            taken+=1;
            i+=1;
            if raw.ends_with('?')||raw.ends_with('!')||raw.ends_with(';')||raw.ends_with('.')||raw.ends_with(','){
                break;
            }
        }
    }
    GoalConstraints{positive_goal:positive.join(" "),excluded}
}
fn excluded_hits(rules:&GoalConstraints,material:&str)->usize{
    let tokens=material_terms(material);
    rules.excluded.intersection(&tokens).count()
}
fn positive_terms(rules:&GoalConstraints)->HashSet<String>{
    let mut wanted=material_terms(&rules.positive_goal);
    wanted.retain(|w|!matches!(w.as_str(),
        "guide"|"documentation"|"document"|"page"|"webpage"|"website"|
        "site"|"article"|"title"|"read"|"open"|"report"|"find"|
        "which"|"what"|"that"|"this"|"explain"|"about"|"show"|
        "their"|"them"|"your"|"user"|"without"|"instead"|"rather"));
    wanted
}
fn positive_hits(rules:&GoalConstraints,material:&str)->usize{
    let wanted=positive_terms(rules);
    wanted.intersection(&material_terms(material)).count()
}
fn semantic_choice_score(rules:&GoalConstraints,stage:&str,material:&str)->i32{
    // No model-specific vocabulary rules. Preserve the existing semantic
    // scorer for ordinary positive goals; for explicit exclusions, compare
    // ONLY affirmed concepts and prefer the current stage.
    let positive=if rules.excluded.is_empty(){
        semantic_core::relevance(&rules.positive_goal,material) as i32
    }else{positive_hits(rules,material) as i32};
    let focused=if rules.excluded.is_empty(){
        semantic_core::stage_relevance(&rules.positive_goal,stage,material) as i32
    }else{
        let wanted=positive_terms(rules);
        let stage_terms=material_terms(stage);
        let current=material_terms(material);
        wanted.intersection(&stage_terms).filter(|w|current.contains(*w)).count() as i32
    };
    (positive*10+focused*14)-(excluded_hits(rules,material) as i32*40)
}

fn topic_material(label:&str,href:Option<&str>)->String{
    let path=href.and_then(|h|Url::parse(h).ok())
        .map(|u|u.path().replace(['-','_','/']," ")).unwrap_or_default();
    format!("{label} {path}")
}

/// The exact same ranked controls and native choice grammar are presented
/// to all models. The ranking is advisory and only uses observed labels/paths.
pub fn rank_observed_nodes(nodes:&mut Vec<Value>,goal:&str,stage:&str,preferred:&[String]){
    let rules=goal_constraints(goal);
    // The same semantic exclusions constrain the actual action schema for
    // every model, not merely a prompt suggestion that a small model may
    // ignore. Do not remove form controls or non-link navigation affordances.
    // All excluded links remain in the native DOM and policy checks.
    if !rules.excluded.is_empty(){
        nodes.retain(|node|{
            let tag=node["tag"].as_str().unwrap_or("");
            let role=node["role"].as_str().unwrap_or("");
            if tag!="a" && role!="link"{return true;}
            let material=topic_material(node["label"].as_str().unwrap_or(""),
                node["href"].as_str());
            !(excluded_hits(&rules,&material)>0 &&
                semantic_choice_score(&rules,stage,&material)<=0)
        });
    }
    nodes.sort_by_key(|node|{
        let id=node["node_id"].as_str().unwrap_or("");
        let role=node["role"].as_str().unwrap_or("");
        let label=node["label"].as_str().unwrap_or("");
        let material=topic_material(label,node["href"].as_str());
        let search=role=="searchbox" || node["search_state"].as_str().is_some_and(|s|s=="empty"||s=="filled");
        let search_stage=stage.to_ascii_lowercase().contains("search")
            ||stage.to_ascii_lowercase().contains("enter ");
        let excluded=excluded_hits(&rules,&material)>0;
        // Host-preferred aliases cannot promote a disallowed link above a
        // positive goal match. Keep popup options ahead for form workflows.
        let score=semantic_choice_score(&rules,stage,&material)
            +if search && search_stage {15}else{0}
            +if node["bbox"]["in_viewport"]==true {2}else{0}
            +if !excluded && preferred.iter().any(|p|p==id){8}else{0};
        let priority=if role=="option"{0}else{1};
        (priority,std::cmp::Reverse(score))
    });
}

fn node_score(rules:&GoalConstraints,stage:&str,label:&str,href:Option<&str>)->i32{
    semantic_choice_score(rules,stage,&topic_material(label,href))
}
fn check_observed_link(
    goal:&str,stage:&str,page:&DomSnapshot,node:&super::dom_extractor::DomNodeSummary
)->Result<(),&'static str>{
    if node.is_sensitive {return Err("protected_control");}
    let rules=goal_constraints(goal);
    let material=topic_material(&node.label,node.href.as_deref());
    let chosen=node_score(&rules,stage,&node.label,node.href.as_deref());
    // A link about explicitly excluded concepts cannot be counted as the
    // objective solely because those words appeared in the user's prompt.
    if excluded_hits(&rules,&material)>0 && chosen<=0 {
        return Err("link_matches_excluded_goal_concept");
    }
    let best=page.interactive_nodes.iter()
        .filter(|n|!n.is_sensitive&&!n.is_submit&&(n.tag=="a"||n.role=="link"))
        .map(|n|node_score(&rules,stage,&n.label,n.href.as_deref()))
        .max().unwrap_or_default();
    if best>=24 && chosen<=0 {
        Err("unrelated_link_when_relevant_link_observed")
    }else{Ok(())}
}

/// A schema-valid proposal can still be an obviously irrelevant decision.
/// Reject only high-confidence mistakes; ambiguous intermediate steps still
/// go through native policy and require fresh post-action observations.
pub fn assess_proposal(goal:&str,stage:&str,page:&DomSnapshot,action:&BrowserAction)
    ->Result<(),&'static str>{
    match action {
        BrowserAction::Scroll{delta_y:0}=>Err("zero_scroll"),
        BrowserAction::TypeText{text,..} if action_intelligence::invalid_search_payload(text)
            =>Err("placeholder_or_metadata_as_input"),
        BrowserAction::Navigate{url}=>{
            let target=Url::parse(url).map_err(|_|"invalid_destination")?;
            let current=Url::parse(&page.origin).ok();
            if current.as_ref().is_some_and(|v|v==&target)
                && !["reload","refresh"].iter().any(|w|goal.to_ascii_lowercase().contains(w)){
                return Err("same_page_navigation_without_new_observation");
            }
            // Only apply semantic exclusions to links actually observed on
            // the current page. A URL explicitly authored by the user remains
            // governed by the existing native navigation policy.
            let explicit=super::policy::requested_compound_page_entry_url(goal)
                .is_some_and(|u|u==target);
            if deliberation::read_only(goal) && !explicit {
                if let Some(link)=page.interactive_nodes.iter().find(|n|
                    n.href.as_deref().and_then(|h|Url::parse(h).ok())
                        .is_some_and(|u|u==target)){
                    check_observed_link(goal,stage,page,link)?;
                }
            }
            Ok(())
        }
        BrowserAction::Click{node_id,is_submit:false,..} if deliberation::read_only(goal)=>{
            let node=page.interactive_nodes.iter().find(|n|n.node_id==*node_id)
                .ok_or("control_not_observed")?;
            // Buttons and menus can be necessary prerequisites; judge only
            // an observed non-submit link against explicitly excluded topics.
            if node.tag!="a" && node.role!="link"{return Ok(());}
            check_observed_link(goal,stage,page,node)
        }
        _=>Ok(())
    }
}

/// The browser acknowledged an action, but goal progress is not assumed until
/// an independently captured post-action DOM shows a meaningful effect.
/// Navigation to a different arbitrary URL is not proof by itself.
pub fn observed_progress(
    goal:&str,stage:&str,before:&DomSnapshot,after:&DomSnapshot,action:&BrowserAction,
    browser_changed:bool
)->bool{
    if !browser_changed || !action_intelligence::effect_observed(goal,stage,before,after,action){
        return false;
    }
    if before.origin!=after.origin && deliberation::read_only(goal) {
        let rules=goal_constraints(goal);
        let path=Url::parse(&after.origin).ok()
            .map(|u|u.path().replace(['-','_','/']," "))
            .unwrap_or_default();
        let identity=format!("{} {}",after.title,path);
        // A destination titled "Polling Techniques" must not count as
        // progress toward a goal to react to interfaces WITHOUT polling.
        // Rendered article content alone cannot override an off-topic title.
        if excluded_hits(&rules,&identity)>0 &&
            semantic_choice_score(&rules,stage,&identity)<=0 {
            return false;
        }
        let exact_user_source=super::policy::requested_compound_page_entry_url(goal)
            .is_some_and(|u|u.as_str().trim_end_matches('/')==
                after.origin.trim_end_matches('/'));
        if !exact_user_source && positive_terms(&rules).len()>=2 &&
            positive_hits(&rules,&identity)==0 &&
            positive_hits(&rules,&after.text_excerpt)==0 {
            return false;
        }
    }
    if let BrowserAction::Navigate{url}=action {
        if let (Ok(intended),Ok(actual))=(Url::parse(url),Url::parse(&after.origin)){
            if intended.origin()!=actual.origin() &&
                semantic_core::navigation_relevance(goal,stage,after)==0 &&
                semantic_core::relevance(goal,&after.text_excerpt)==0 {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests{
    use super::*;
    use super::super::dom_extractor::{BoundingBox,DomNodeSummary};
    fn link(id:&str,label:&str,href:&str)->DomNodeSummary{
        DomNodeSummary{node_id:id.into(),tag:"a".into(),role:"link".into(),
            label:label.into(),href:Some(href.into()),checked:None,
            options:vec![],search_state:None,is_submit:false,is_sensitive:false,
            bbox:Some(BoundingBox{x:0.,y:0.,width:90.,height:30.,in_viewport:true})}
    }
    fn page(url:&str,links:Vec<DomNodeSummary>)->DomSnapshot{
        DomSnapshot{origin:url.into(),title:"Documentation search results".into(),
            text_excerpt:"Documentation search results".into(),interactive_nodes:links,
            structure:Default::default()}
    }
    const NEGATED_GOAL:&str="Which documentation guide explains reacting to changing interfaces without constantly polling? Open that guide and report its page title.";
    const NEGATED_STAGE:&str="Open documentation guide explaining reactive interfaces";
    #[test]
    fn negated_concepts_are_not_positive_task_requirements(){
        for goal in [
            NEGATED_GOAL,
            "Find a guide for event callbacks; avoid polling.",
            "Find event callbacks excluding polling techniques.",
            "Find event callbacks instead of frequent polling.",
            "Find event callbacks rather than polling.",
            "Find event callbacks; do not use polling.",
            "Find event callbacks; never use polling.",
        ]{
            let rules=goal_constraints(goal);
            assert!(rules.excluded.contains("poll"),"{goal}: {rules:?}");
            assert!(!material_terms(&rules.positive_goal).contains("poll"),"{goal}");
        }
        assert!(goal_constraints("Find a guide about polling").excluded.is_empty());
        assert!(goal_constraints("Find not only polling, but event observers").excluded.is_empty());
    }
    #[test]
    fn negative_constraints_rank_visible_controls_across_reordered_pages(){
        for rotate in 0..4{
            let mut nodes=vec![
                serde_json::json!({"node_id":"polling","role":"link","tag":"a",
                    "label":"Read Polling Techniques","href":"http://127.0.0.1:5033/polling"}),
                serde_json::json!({"node_id":"account","role":"link","tag":"a",
                    "label":"Read Account Overview","href":"http://127.0.0.1:5033/account"}),
                serde_json::json!({"node_id":"reactive","role":"link","tag":"a",
                    "label":"Read Reactive UI Guide","href":"http://127.0.0.1:5033/reactive"}),
                serde_json::json!({"node_id":"appearance","role":"link","tag":"a",
                    "label":"Read Appearance Guide","href":"http://127.0.0.1:5033/appearance"})
            ];
            nodes.rotate_left(rotate);
            // A previous advisor's preferred ID must not override a hard
            // user exclusion. Role and provider do not affect this ordering.
            rank_observed_nodes(&mut nodes,NEGATED_GOAL,NEGATED_STAGE,&["polling".into()]);
            assert_eq!(nodes[0]["node_id"],"reactive","rotation {rotate}");
            assert!(nodes.iter().all(|n|n["node_id"]!="polling"),
                "Excluded link must not enter a model's permitted-action schema");
        }
    }
    #[test]
    fn rejects_click_and_navigation_to_explicitly_excluded_topic(){
        let start=page("http://127.0.0.1:5033/",vec![
            link("bad","Read Polling Techniques","http://127.0.0.1:5033/polling"),
            link("good","Read Reactive UI Guide","http://127.0.0.1:5033/reactive")]);
        let bad=BrowserAction::Click{node_id:"bad".into(),
            element_label:"Read Polling Techniques".into(),is_submit:false};
        let good=BrowserAction::Click{node_id:"good".into(),
            element_label:"Read Reactive UI Guide".into(),is_submit:false};
        assert_eq!(assess_proposal(NEGATED_GOAL,NEGATED_STAGE,&start,&bad),
            Err("link_matches_excluded_goal_concept"));
        assert!(assess_proposal(NEGATED_GOAL,NEGATED_STAGE,&start,&good).is_ok());
        assert_eq!(assess_proposal(NEGATED_GOAL,NEGATED_STAGE,&start,
            &BrowserAction::Navigate{url:"http://127.0.0.1:5033/polling".into()}),
            Err("link_matches_excluded_goal_concept"));
    }
    #[test]
    fn wrong_page_navigation_does_not_become_goal_progress(){
        let before=page("http://127.0.0.1:5033/",vec![]);
        let mut wrong=page("http://127.0.0.1:5033/polling",vec![]);
        wrong.title="Polling Techniques".into();
        wrong.text_excerpt="Learn repeated timer-based page polling techniques.".into();
        let mut right=page("http://127.0.0.1:5033/reactive",vec![]);
        right.title="Reactive UI Guide".into();
        right.text_excerpt="Respond to changing interfaces through DOM change events.".into();
        let selected=BrowserAction::Click{node_id:"bad".into(),
            element_label:"Read Polling Techniques".into(),is_submit:false};
        assert!(!observed_progress(NEGATED_GOAL,NEGATED_STAGE,&before,&wrong,&selected,true));
        assert!(observed_progress(NEGATED_GOAL,NEGATED_STAGE,&before,&right,
            &BrowserAction::Navigate{url:right.origin.clone()},true));
    }
    #[test]
    fn all_models_receive_a_ranked_relevant_control_over_page_chrome(){
        let mut nodes=vec![];
        for i in 0..22{
            nodes.push(serde_json::json!({"node_id":format!("chrome-{i}"),"role":"link",
                "tag":"a","label":"Home","href":"https://docs.example.org/"}));
        }
        nodes.push(serde_json::json!({"node_id":"goal-link","tag":"a","role":"link",
            "label":"Rust ownership and borrowing documentation",
            "href":"https://docs.example.org/rust/ownership-borrowing"}));
        rank_observed_nodes(&mut nodes,"Find Rust ownership and borrowing documentation",
            "Open Rust ownership documentation",&[]);
        assert_eq!(nodes[0]["node_id"],"goal-link");
    }
    #[test]
    fn reject_valid_json_actions_that_do_not_advance_goal(){
        let goal="Find Rust ownership and borrowing documentation";
        let p=page("https://docs.example.org/search",vec![
            link("home","Home","https://docs.example.org/"),
            link("target","Rust ownership and borrowing documentation",
                "https://docs.example.org/rust/ownership-borrowing")]);
        let bad=BrowserAction::Click{node_id:"home".into(),element_label:"Home".into(),is_submit:false};
        let good=BrowserAction::Click{node_id:"target".into(),
            element_label:"Rust ownership and borrowing documentation".into(),is_submit:false};
        assert_eq!(assess_proposal(goal,"Open Rust ownership docs",&p,&bad),
            Err("unrelated_link_when_relevant_link_observed"));
        assert!(assess_proposal(goal,"Open Rust ownership docs",&p,&good).is_ok());
        assert_eq!(assess_proposal(goal,"Open Rust ownership docs",&p,
            &BrowserAction::Navigate{url:p.origin.clone()}),
            Err("same_page_navigation_without_new_observation"));
        assert!(assess_proposal(goal,"Open Rust ownership docs",&p,
            &BrowserAction::Scroll{delta_y:500}).is_ok());
    }
    #[test]
    fn snapshot_change_alone_does_not_establish_progress(){
        let goal="Find Rust ownership and borrowing documentation";
        let p=page("https://docs.example.org/search",vec![]);
        assert!(!observed_progress(goal,"Open Rust docs",&p,&p,
            &BrowserAction::Scroll{delta_y:500},false));
        let offsite=page("https://unrelated.example.net/unconnected",vec![]);
        assert!(!observed_progress(goal,"Open Rust docs",&p,&offsite,
            &BrowserAction::Navigate{url:"https://docs.example.org/rust/ownership".into()},true));
    }
}
