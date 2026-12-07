use http_body_util::BodyExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use vercel_runtime::{run, service_fn, Error, Request};

#[derive(Deserialize, Serialize, Default)]
struct ProfilePayload {
    #[serde(default)]
    coins: u32,
    #[serde(default)]
    wins: u32,
    #[serde(default)]
    best_lap_ms: u32,
    #[serde(default = "default_mask")]
    unlocked_mask: u8,
}

fn default_mask() -> u8 {
    1
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    run(service_fn(handler)).await
}

async fn handler(req: Request) -> Result<Value, Error> {
    let bytes = req.into_body().collect().await?.to_bytes();
    let mut p: ProfilePayload = serde_json::from_slice(&bytes).unwrap_or_default();
    p.unlocked_mask |= 1;

    Ok(json!({
        "status": "saved",
        "coins": p.coins,
        "wins": p.wins,
        "best_lap_ms": p.best_lap_ms,
        "unlocked_mask": p.unlocked_mask
    }))
}
