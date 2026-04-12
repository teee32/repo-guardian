use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::model::{ScanTarget, ScorecardSummary};

pub fn run(target: &ScanTarget) -> ScorecardSummary {
    let ScanTarget::GitHub { owner, repo } = target else {
        return ScorecardSummary {
            enabled: false,
            source: "disabled".to_string(),
            score: None,
            note: Some("scorecard is only attempted for remote GitHub scans".to_string()),
        };
    };

    let repo_url = format!("https://github.com/{owner}/{repo}");
    let child = Command::new("scorecard")
        .args(["--repo", &repo_url, "--format", "json"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();

    match child {
        Ok(mut child) => {
            let deadline = Instant::now() + Duration::from_secs(8);
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => match child.wait_with_output() {
                        Ok(output) if output.status.success() => {
                            return parse_scorecard_output(&output.stdout);
                        }
                        Ok(output) => {
                            return ScorecardSummary {
                                enabled: false,
                                source: "scorecard-cli".to_string(),
                                score: None,
                                note: Some(format!(
                                    "scorecard exited with status {}; continuing with built-in heuristics",
                                    output.status
                                )),
                            };
                        }
                        Err(error) => {
                            return ScorecardSummary {
                                enabled: false,
                                source: "scorecard-cli".to_string(),
                                score: None,
                                note: Some(format!(
                                    "scorecard output could not be collected ({error}); continuing with built-in heuristics"
                                )),
                            };
                        }
                    },
                    Ok(None) => {
                        if Instant::now() >= deadline {
                            let _ = child.kill();
                            let _ = child.wait();
                            return ScorecardSummary {
                                enabled: false,
                                source: "scorecard-cli".to_string(),
                                score: None,
                                note: Some(
                                    "scorecard timed out after 8s; continuing with built-in heuristics"
                                        .to_string(),
                                ),
                            };
                        }
                        thread::sleep(Duration::from_millis(100));
                    }
                    Err(error) => {
                        return ScorecardSummary {
                            enabled: false,
                            source: "scorecard-cli".to_string(),
                            score: None,
                            note: Some(format!(
                                "scorecard failed to start cleanly ({error}); continuing with built-in heuristics"
                            )),
                        };
                    }
                }
            }
        }
        Err(error) => ScorecardSummary {
            enabled: false,
            source: "scorecard-cli".to_string(),
            score: None,
            note: Some(format!(
                "scorecard unavailable ({error}); continuing with built-in heuristics"
            )),
        },
    }
}

fn parse_scorecard_output(stdout: &[u8]) -> ScorecardSummary {
    let parsed = serde_json::from_slice::<Value>(stdout);
    let Ok(value) = parsed else {
        return ScorecardSummary {
            enabled: false,
            source: "scorecard-cli".to_string(),
            score: None,
            note: Some(
                "scorecard returned invalid JSON; continuing with built-in heuristics".to_string(),
            ),
        };
    };

    let score = value
        .get("score")
        .and_then(Value::as_f64)
        .or_else(|| average_check_score(&value));

    ScorecardSummary {
        enabled: true,
        source: "scorecard-cli".to_string(),
        score,
        note: score.is_none().then(|| {
            "scorecard output had no aggregate score; built-in heuristics remain authoritative"
                .to_string()
        }),
    }
}

fn average_check_score(value: &Value) -> Option<f64> {
    let checks = value.get("checks")?.as_array()?;
    let mut total = 0.0_f64;
    let mut count = 0.0_f64;

    for item in checks {
        if let Some(score) = item.get("score").and_then(Value::as_f64) {
            total += score;
            count += 1.0;
        }
    }

    (count > 0.0).then_some(total / count)
}

#[cfg(test)]
mod tests {
    use super::average_check_score;
    use serde_json::json;

    #[test]
    fn averages_check_scores() {
        let value = json!({
            "checks": [
                {"name": "Branch-Protection", "score": 7.0},
                {"name": "Security-Policy", "score": 9.0}
            ]
        });

        assert_eq!(average_check_score(&value), Some(8.0));
    }
}
