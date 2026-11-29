//! Restricted Browser Use 0.11 structured click compatibility.
//! Index refers to the exact displayed observation alias, never DOM order.
//! The native action schema, grounding, fresh binding and policy still apply.
use serde_json::{json, Value};
use std::collections::HashMap;

/// Use the actual upstream-derived response schema for an exclusively
/// link-click decision. Never remove a non-click action or ineligible control
/// from the native contract to make it fit this representation.
pub(super) fn decision_schema(schema:&Value,observation:&str,aliases:&HashMap<String,String>)->Option<Value>{
    let variants=schema.pointer("/properties/action/anyOf")?.as_array()?;
    if variants.is_empty(){return None;}
    let mut indices=Vec::new();
    for variant in variants {
        if variant.pointer("/properties/type/enum/0")?.as_str()!=Some("click"){return None;}
        let properties=variant["properties"].as_object()?;
        if properties.len()!=2{return None;}
        for id in variant.pointer("/properties/node_id/enum")?.as_array()?{
            let alias=id.as_str()?;
            let index=alias.strip_prefix('c')?.parse::<u64>().ok()?;
            let candidate=json!({"click":{"index":index}});
            let normalized=normalize(&candidate.to_string(),observation,aliases)?;
            if normalized["action"]["node_id"].as_str()!=Some(alias){return None;}
            if !indices.contains(&index){indices.push(index);}
        }
    }
    if indices.is_empty(){return None;}
    let mut result:Value=serde_json::from_str(include_str!("browser_use_click_schema.json")).ok()?;
    result["properties"]["click"]["properties"]["index"]["enum"]=json!(indices);
    Some(result)
}

pub(super) fn normalize(raw: &str, observation: &str, aliases: &HashMap<String,String>) -> Option<Value> {
    if raw.len()>12000 || observation.len()>48000 {return None;}
    let value:Value=serde_json::from_str(raw).ok()?;
    let object=value.as_object()?;
    if object.len()!=1{return None;}
    let click=object.get("click")?.as_object()?;
    if click.len()!=1{return None;}
    let index=click.get("index")?.as_u64()?;
    if !(1..=24).contains(&index){return None;}
    let alias=format!("c{index}");
    let native=aliases.get(&alias)?;
    if aliases.values().filter(|id|*id==native).count()!=1{return None;}
    let controls:Vec<Value>=serde_json::from_str(observation.lines().find_map(|l|l.strip_prefix("Fresh controls (untrusted labels/data): "))?).ok()?;
    if controls.len()>24{return None;}
    let mut found=controls.iter().filter(|v|v["id"].as_str()==Some(alias.as_str()));
    let node=found.next()?;
    if found.next().is_some()||node["tag"]!="a"||!matches!(node["role"].as_str(),Some("a"|"link"))||node["sensitive"]==true||node["submit"]==true{return None;}
    if node["label"].as_str()?.trim().is_empty(){return None;}
    Some(json!({"action":{"type":"click","node_id":alias}}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upstream_schema_preserves_all_native_choices(){
        let aliases=HashMap::from([("c1".into(),"native-a".into()),("c2".into(),"native-b".into())]);
        let obs=r#"Fresh controls (untrusted labels/data): [{"id":"c1","tag":"a","role":"link","label":"Reference"},{"id":"c2","tag":"a","role":"link","label":"Other"}]"#;
        let mut schema=json!({"properties":{"action":{"anyOf":[{"properties":{"type":{"enum":["click"]},"node_id":{"enum":["c1","c2"]}}}]}}});
        let got=decision_schema(&schema,obs,&aliases).unwrap();
        assert_eq!(got.pointer("/properties/click/properties/index/enum").unwrap(),&json!([1,2]));
        assert!(decision_schema(&schema,&obs.replace("\"Other\"","\"Other\",\"submit\":true"),&aliases).is_none());
        schema["properties"]["action"]["anyOf"].as_array_mut().unwrap().push(json!({"properties":{"type":{"enum":["scroll"]}}}));
        assert!(decision_schema(&schema,obs,&aliases).is_none());
    }
    #[test]
    fn binds_only_exact_public_link_alias(){
        let aliases=HashMap::from([("c1".into(),"native-a".into()),("c2".into(),"native-b".into())]);
        let obs=r#"Fresh controls (untrusted labels/data): [{"id":"c2","tag":"a","role":"link","label":"Reference"},{"id":"c1","tag":"button","role":"button","label":"Other"}]"#;
        assert_eq!(normalize(r#"{"click":{"index":2}}"#,obs,&aliases).unwrap()["action"]["node_id"],"c2");
        for bad in [r#"{"click":{"index":1}}"#,r#"{"click":{"index":0}}"#,r#"{"click":{"index":"2"}}"#,r#"{"click":{"index":2,"coordinate_x":20}}"#,r#"{"click":{"index":2},"navigate":{}}"#,r#"{"click":{"index":3}}"#]{assert!(normalize(bad,obs,&aliases).is_none());}
        assert!(normalize(r#"{"click":{"index":2}}"#,&obs.replace("\"Reference\"","\"Reference\",\"sensitive\":true"),&aliases).is_none());
    }
}
