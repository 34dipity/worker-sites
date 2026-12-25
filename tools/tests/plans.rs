use serde_json::json;
use worker_sites::inspect;

#[test]
fn checks_complete_imports() {
    let targets = ["worker.site".to_owned()].into();
    let mut plan = json!({
    "format_version":"1.2", "complete":true,"errored":false,"applyable":true,
    "resource_changes":[{"address":"worker.site","mode":"managed","change":{"actions":["no-op"],"importing":{"id":"example"}}}]
    });
    assert_eq!(inspect(&plan, &targets).unwrap(), 1);
    for actions in [
        json!(["update"]),
        json!(["delete", "create"]),
        json!(["create", "delete"]),
        json!(["delete"]),
        json!(["create"]),
        json!(["forget"]),
        json!(["unknown"]),
        json!([]),
    ] {
        let mut changed = plan.clone();
        changed["resource_changes"][0]["change"]["actions"] = actions;
        assert!(inspect(&changed, &targets).is_err());
    }
    for (key, value) in [
        ("complete", json!(false)),
        ("errored", json!(true)),
        ("applyable", json!(false)),
        ("action_invocations", json!([{}])),
        ("resource_changes", json!([])),
        ("deferred_changes", json!([{}])),
        ("format_version", json!("2.0")),
    ] {
        let mut changed = plan.clone();
        changed[key] = value;
        assert!(inspect(&changed, &targets).is_err(), "{key}");
    }
    assert!(inspect(&plan, &["worker.other".to_owned()].into()).is_err());
    plan["applyable"] = json!(false);
    plan["resource_changes"][0]["change"] = json!({"actions":["no-op"]});
    assert_eq!(inspect(&plan, &targets).unwrap(), 0);
}
