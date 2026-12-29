//! The command of the investment streaks. Today is 2025-03-31.

use serde_json::{Value, json};

use crate::common::App;

fn streaks(app: &App, goal: &Value) -> Value {
    app.ok("streaks", json!({ "goal": goal, "currency": "EUR" }))
}

/// Months in a row, first and last month.
fn summary(streak: &Value) -> String {
    let part = |key: &str| streak[key].as_str().unwrap()[..7].to_owned();
    format!("{} {} {}", streak["months"], part("first"), part("last"))
}

#[test]
fn the_demo_has_a_streak_that_goes_on_and_a_longer_one() {
    let app = App::demo();
    let found = streaks(&app, &Value::Null);
    assert_eq!(summary(&found["current"]), "3 2024-12 2025-02");
    assert_eq!(summary(&found["longest"]), "4 2024-05 2024-08");
    assert_eq!(found["failure"], Value::Null);
    let months = found["lastMonths"].as_array().unwrap();
    assert_eq!(months.len(), 12);
    let march = json!({ "month": "2025-03-01", "purchases": 0, "amount": "0", "counts": false });
    assert_eq!(months[11], march);
    let february =
        json!({ "month": "2025-02-01", "purchases": 1, "amount": "204.8", "counts": true });
    assert_eq!(months[10], february);

    // An empty goal is none, and one of 200 euros is reached in February only.
    assert_eq!(streaks(&app, &json!(" ")), found);
    let with_goal = streaks(&app, &json!("200"));
    assert_eq!(summary(&with_goal["current"]), "1 2025-02 2025-02");

    let accounts = app.ok("accounts", json!({}));
    let broker = json!({ "account": accounts[0]["id"], "goal": null, "currency": "USD" });
    assert_eq!(app.ok("streaks", broker)["current"], Value::Null);
}

#[test]
fn refuses_a_goal_that_is_not_one() {
    let app = App::in_memory();
    let refused = |goal: &str| app.err("streaks", json!({ "goal": goal, "currency": "EUR" }));
    for (goal, code) in [
        ("0", "not_positive"),
        ("-1", "not_positive"),
        ("a", "invalid"),
    ] {
        let error = json!({ "code": code, "field": "monthly_goal" });
        assert_eq!(refused(goal), error, "{goal}");
    }
    let empty = streaks(&app, &json!("1"));
    assert_eq!(
        (&empty["longest"], &empty["current"]),
        (&Value::Null, &Value::Null)
    );
}
