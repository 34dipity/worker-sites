use std::collections::BTreeSet;

use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};

pub fn inspect(plan: &Value, expected: &BTreeSet<String>) -> Result<usize> {
    ensure!(
        !expected.is_empty()
            && plan["format_version"] == "1.2"
            && plan["complete"] == true
            && plan["errored"] == false,
        "Need a complete Terraform plan in a supported format"
    );
    for key in ["action_invocations", "deferred_changes", "resource_drift"] {
        ensure!(
            plan.get(key).is_none_or(|v| v == &json!([])),
            "Review {key} before importing"
        );
    }
    ensure!(
        plan.get("output_changes").is_none_or(|v| v == &json!({})),
        "Unexpected output changes"
    );
    let mut missing = expected.clone();
    let mut imports = 0;
    for row in plan["resource_changes"]
        .as_array()
        .context("No planned resources")?
    {
        let address = row["address"]
            .as_str()
            .context("Missing resource address")?;
        ensure!(
            row["mode"] == "managed"
                && missing.remove(address)
                && row.get("previous_address").is_none()
                && row.get("deposed").is_none(),
            "Unexpected or repeated resource"
        );
        let change = &row["change"];
        ensure!(
            change["actions"] == json!(["no-op"]),
            "Remote change proposed for {address}"
        );
        if let Some(import) = change.get("importing") {
            ensure!(
                import["id"].as_str().is_some_and(|s| !s.trim().is_empty())
                    && import.get("unknown").is_none(),
                "Missing import ID for {address}"
            );
            imports += 1;
        }
    }
    ensure!(missing.is_empty(), "Plan omitted an expected resource");
    ensure!(plan["applyable"] == (imports > 0), "Unexpected plan status");
    Ok(imports)
}
