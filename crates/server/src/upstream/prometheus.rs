//! host の負荷の Prometheus を呼ぶ所（決まりは [`super`]。「負荷との比較」の load だけ）。HTTP API の `GET /api/v1/query_range` で、
//! `node_load1`（job `node`）を読む。
//!
//! - 送る問いの字（[`QUERY`]）は、ここで決めた物だけ。画面の引数から組まない（引数から作るのは、時刻と点の間の数だけ）。
//! - 待つのは 1 度に [`TIMEOUT`]（つなぐ・送る・答えを読み終えるまでの全部）。送り直さない。接続は使い回さない。
//! - 聞けなかった訳は、castlist と同じ字（`upstream-failed` の `service` が `prometheus`）。詳しい字は記録に書き、答えの本文の字は
//!   記録に出さない（誤りの型の名 `errorType` まで）。
use axum::body::Bytes;
use axum::http::{Request, StatusCode};
use http_body_util::{BodyExt, Empty, Limited};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use serde_json::Value;
use token_usage_view_core::observatory::{Load, Samples};
use token_usage_view_core::query;
use token_usage_view_core::text::Text;

use super::{TIMEOUT, slow};

/// 送る問い（PromQL）。host の 1 分の load。
pub const QUERY: &str = r#"node_load1{job="node"}"#;

/// 呼ぶ先の名（記録と、画面の訳に書く）。
pub const NAME: &str = "prometheus";

/// 答えの本文の上限（31 日・30 分ごとでも 1,500 点ほどで、100 KiB に届かない）。
const BODY_LIMIT: usize = 4 * 1024 * 1024;

/// host の負荷の Prometheus。
#[derive(Clone, Debug)]
pub struct Prometheus {
    /// 聞く先（`http://<host>:<port>`）。
    pub api: String,
    client: Client<HttpConnector, Empty<Bytes>>,
}

impl Prometheus {
    /// `api` は、聞く先（`http://<host>:<port>`）。
    pub fn new(api: &str) -> Self {
        let mut connector = HttpConnector::new();
        connector.set_connect_timeout(Some(TIMEOUT));
        let client = Client::builder(TokioExecutor::new())
            .pool_max_idle_per_host(0)
            .build(connector);
        Self {
            api: api.trim_end_matches('/').to_owned(),
            client,
        }
    }

    /// 点 `samples` の load。聞けなければ、画面に出す訳。
    pub async fn load(&self, samples: Samples) -> Result<Load, Text> {
        let Samples { start, end, step } = samples;
        let uri = format!(
            "{}/api/v1/query_range?query={}&start={start}&end={end}&step={step}",
            self.api,
            query::encode(QUERY)
        );
        match tokio::time::timeout(TIMEOUT, self.ask(&uri)).await {
            Ok(answer) => answer,
            Err(_) => {
                self.log("timeout");
                Err(failed(slow()))
            }
        }
    }

    async fn ask(&self, uri: &str) -> Result<Load, Text> {
        let request = Request::get(uri)
            .body(Empty::new())
            .map_err(|e| self.fail(e, Text::new("upstream-unreadable")))?;
        let response = self.client.request(request).await.map_err(|e| {
            let why = if e.is_connect() {
                Text::new("upstream-unreachable")
            } else {
                Text::new("upstream-unreadable")
            };
            self.fail(chain(&e), why)
        })?;
        let status = response.status();
        let body = Limited::new(response.into_body(), BODY_LIMIT)
            .collect()
            .await
            .map_err(|e| {
                self.fail(
                    format!("{} {e}", status.as_u16()),
                    Text::new("upstream-unreadable"),
                )
            })?
            .to_bytes();
        if status != StatusCode::OK {
            // 誤りの答えは `{"status":"error","errorType":…,"error":…}`。型の名だけを記録に書く。
            let kind = serde_json::from_slice::<Value>(&body)
                .ok()
                .and_then(|v| v["errorType"].as_str().map(str::to_owned))
                .unwrap_or_else(|| "（型の名が無い）".to_owned());
            self.log(format!("{} {kind}", status.as_u16()));
            return Err(failed(
                Text::new("upstream-returned").with("status", status.as_u16()),
            ));
        }
        parse(&body)
            .ok_or_else(|| self.fail("200 unreadable answer", Text::new("upstream-unreadable")))
    }

    fn fail(&self, error: impl std::fmt::Display, why: Text) -> Text {
        self.log(error);
        failed(why)
    }

    fn log(&self, error: impl std::fmt::Display) {
        tracing::warn!(upstream = NAME, api = self.api, operation = "query_range", %error, "呼ぶ先に聞けない");
    }
}

/// 聞けなかった訳（castlist と同じ字）。
pub fn failed(why: Text) -> Text {
    Text::new("upstream-failed")
        .with("service", NAME)
        .with("why", why)
}

/// 誤りと、その訳の鎖。
fn chain(e: &dyn std::error::Error) -> String {
    let mut out = e.to_string();
    let mut source = e.source();
    while let Some(e) = source {
        out.push_str(": ");
        out.push_str(&e.to_string());
        source = e.source();
    }
    out
}

/// `query_range` の答え（`{"status":"success","data":{"resultType":"matrix","result":[{"metric":{…},"values":[[時刻, "値"], …]}]}}`）
/// を読む。系列が無ければ点の無い load。系列が 2 つ以上なら、label の字の順の初めの物（host 1 つなら系列は 1 つ）。
/// 時刻は秒に丸め、数でない値（`NaN` など）の点は除く。形が違えば無い。
pub fn parse(body: &[u8]) -> Option<Load> {
    let answer: Value = serde_json::from_slice(body).ok()?;
    if answer["status"] != "success" || answer["data"]["resultType"] != "matrix" {
        return None;
    }
    let mut series: Vec<&Value> = answer["data"]["result"].as_array()?.iter().collect();
    series.sort_by_key(|one| one["metric"].to_string());
    let Some(first) = series.first() else {
        return Some(Load::default());
    };
    let mut points = Vec::new();
    for point in first["values"].as_array()? {
        let [at, value] = point.as_array()?.as_slice() else {
            return None;
        };
        #[allow(clippy::cast_possible_truncation)]
        let at = at.as_f64()?.round() as i64;
        let value: f64 = value.as_str()?.parse().ok()?;
        if value.is_finite() {
            points.push((at, value));
        }
    }
    Some(Load { points })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 答えの系列を時刻と値の組に読む() {
        let body = br#"{"status":"success","data":{"resultType":"matrix","result":[
            {"metric":{"__name__":"node_load1","instance":"b","job":"node"},"values":[[60,"9"]]},
            {"metric":{"__name__":"node_load1","instance":"a","job":"node"},"values":[[0,"1.5"],[60.0004,"2.25"],[120,"NaN"]]}]}}"#;
        assert_eq!(
            parse(body),
            Some(Load {
                points: vec![(0, 1.5), (60, 2.25)]
            })
        );
        let empty = br#"{"status":"success","data":{"resultType":"matrix","result":[]}}"#;
        assert_eq!(parse(empty), Some(Load::default()));
        for odd in [
            &br#"{"status":"error","errorType":"bad_data","error":"x"}"#[..],
            br#"{"status":"success","data":{"resultType":"vector","result":[]}}"#,
            br#"{"status":"success","data":{"resultType":"matrix","result":[{"values":[[0]]}]}}"#,
            br#"{"status":"success","data":{"resultType":"matrix","result":[{"values":[[0, 1]]}]}}"#,
            b"<html>",
        ] {
            assert_eq!(parse(odd), None, "{}", String::from_utf8_lossy(odd));
        }
    }

    #[test]
    fn 送る問いの字は決めた物だけ() {
        assert_eq!(QUERY, "node_load1{job=\"node\"}");
        assert_eq!(query::encode(QUERY), "node_load1%7Bjob%3D%22node%22%7D");
    }
}
