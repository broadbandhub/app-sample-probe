//! A DNS and reachability probe for broadband gateways.
//!
//! Every interval it times one DNS lookup and one round trip to the
//! address the lookup returned, and every window it prints the totals as
//! one line of JSON and, when a collector is configured, posts the same
//! line to it. It is deliberately small: it is the working example a new
//! working example of an app built from the cpecontainers app template.

mod dns;
mod reach;
mod report;

use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Settings come from the environment because that is the one channel
/// every software module runtime gives an app at install.
struct Config {
    host: String,
    port: u16,
    interval: Duration,
    window: Duration,
    timeout: Duration,
    v6: bool,
    resolver: Option<SocketAddr>,
    resolver_source: &'static str,
    collector: Option<report::Url>,
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn seconds(name: &str, default: u64) -> Duration {
    Duration::from_secs(
        env(name)
            .and_then(|v| v.parse().ok())
            .filter(|s| *s > 0)
            .unwrap_or(default),
    )
}

impl Config {
    fn from_env() -> Result<Config, String> {
        let collector = match env("PROBE_COLLECTOR_URL") {
            Some(u) => {
                Some(report::Url::parse(&u).map_err(|e| format!("PROBE_COLLECTOR_URL: {e}"))?)
            }
            None => None,
        };
        let file = |path: &str| std::fs::read_to_string(path).unwrap_or_default();
        let (resolver, resolver_source) = match env("PROBE_RESOLVER") {
            Some(r) => {
                let address = r
                    .parse()
                    .map_err(|_| format!("PROBE_RESOLVER: {r} is not an address"))?;
                (Some(SocketAddr::new(address, 53)), "setting")
            }
            None => match dns::system_resolver(&file("/etc/resolv.conf")) {
                Some(r) => (Some(r), "resolv.conf"),
                None => match dns::default_gateway(&file("/proc/net/route")) {
                    Some(r) => (Some(r), "gateway"),
                    None => (None, "none"),
                },
            },
        };
        let host = env("PROBE_HOST").unwrap_or_else(|| "example.com".into());
        // An address says its own family. A name is looked up in the one
        // the setting names.
        let v6 = match (host.parse::<IpAddr>(), env("PROBE_IP_VERSION").as_deref()) {
            (Ok(a), _) => a.is_ipv6(),
            (_, None | Some("4")) => false,
            (_, Some("6")) => true,
            (_, Some(v)) => return Err(format!("PROBE_IP_VERSION: {v} is not 4 or 6")),
        };
        Ok(Config {
            host,
            port: env("PROBE_PORT")
                .and_then(|v| v.parse().ok())
                .unwrap_or(443),
            interval: seconds("PROBE_INTERVAL_SECONDS", 5),
            window: seconds("PROBE_WINDOW_SECONDS", 60),
            timeout: Duration::from_millis(2000),
            v6,
            resolver,
            resolver_source,
            collector,
        })
    }
}

/// Totals for one probe over one window. Round trips are in microseconds.
#[derive(Default)]
pub struct Stats {
    pub sent: u32,
    pub received: u32,
    min: u64,
    max: u64,
    sum: u64,
}

impl Stats {
    pub fn record(&mut self, rtt: Option<Duration>) {
        self.sent += 1;
        if let Some(d) = rtt {
            let us = d.as_micros() as u64;
            self.min = if self.received == 0 {
                us
            } else {
                self.min.min(us)
            };
            self.max = self.max.max(us);
            self.sum += us;
            self.received += 1;
        }
    }

    /// JSON for the window. A probe that got no answer reports null round
    /// trips, never zero: zero is a measurement.
    pub fn json(&self) -> String {
        if self.received == 0 {
            return format!(
                r#"{{"sent":{},"received":0,"min_us":null,"mean_us":null,"max_us":null}}"#,
                self.sent
            );
        }
        format!(
            r#"{{"sent":{},"received":{},"min_us":{},"mean_us":{},"max_us":{}}}"#,
            self.sent,
            self.received,
            self.min,
            self.sum / self.received as u64,
            self.max
        )
    }
}

fn main() {
    let once = std::env::args().any(|a| a == "--once");
    let mut cfg = match Config::from_env() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("probe: {e}");
            std::process::exit(2);
        }
    };
    if once {
        cfg.interval = Duration::from_secs(1);
        cfg.window = Duration::from_secs(3);
    }
    let literal: Option<IpAddr> = cfg.host.parse().ok();
    let mut pinger = reach::Reach::new(cfg.v6, cfg.timeout);

    loop {
        let started = Instant::now();
        let (mut dns_stats, mut reach_stats) = (Stats::default(), Stats::default());
        let mut dns_error: Option<&'static str> = None;
        while started.elapsed() < cfg.window {
            let tick = Instant::now();
            let address = match (literal, cfg.resolver) {
                (Some(a), _) => Some(a),
                (None, Some(resolver)) => {
                    match dns::lookup(resolver, &cfg.host, dns::record_type(cfg.v6), cfg.timeout) {
                        Ok((a, rtt)) => {
                            dns_stats.record(Some(rtt));
                            Some(a)
                        }
                        Err(e) => {
                            dns_stats.record(None);
                            dns_error = Some(e);
                            None
                        }
                    }
                }
                (None, None) => {
                    dns_error = Some("no resolver");
                    None
                }
            };
            if let Some(a) = address {
                reach_stats.record(pinger.round_trip(SocketAddr::new(a, cfg.port)));
            }
            std::thread::sleep(cfg.interval.saturating_sub(tick.elapsed()));
        }

        let line = format!(
            r#"{{"app":"probe","version":"{}","time":{},"host":"{}","ip_version":{},"resolver":{},"resolver_source":"{}","dns":{},"dns_error":{},"reach":{},"reach_method":"{}"}}"#,
            env!("CARGO_PKG_VERSION"),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
            report::escape(&cfg.host),
            if cfg.v6 { 6 } else { 4 },
            cfg.resolver
                .map(|r| format!("\"{}\"", r.ip()))
                .unwrap_or_else(|| "null".into()),
            cfg.resolver_source,
            if literal.is_some() {
                "null".into()
            } else {
                dns_stats.json()
            },
            dns_error
                .map(|e| format!("\"{e}\""))
                .unwrap_or_else(|| "null".into()),
            reach_stats.json(),
            pinger.method(),
        );
        println!("{line}");
        if let Some(url) = &cfg.collector {
            if let Err(e) = report::post(url, &line, cfg.timeout) {
                eprintln!("probe: collector: {e}");
            }
        }
        if once {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_report_null_when_nothing_answered() {
        let mut s = Stats::default();
        s.record(None);
        assert_eq!(
            s.json(),
            r#"{"sent":1,"received":0,"min_us":null,"mean_us":null,"max_us":null}"#
        );
    }

    #[test]
    fn stats_aggregate() {
        let mut s = Stats::default();
        for us in [300, 100, 200] {
            s.record(Some(Duration::from_micros(us)));
        }
        s.record(None);
        assert_eq!(
            s.json(),
            r#"{"sent":4,"received":3,"min_us":100,"mean_us":200,"max_us":300}"#
        );
    }
}
