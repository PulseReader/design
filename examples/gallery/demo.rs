use pulse_design::*;

pub const START: Millis = 1_797_933_600_000;
const LENGTH: Millis = 16_320 * SECOND;

pub struct File {
    pub name: &'static str,
    pub start: Millis,
}

pub struct Log {
    pub name: &'static str,
    pub format: &'static str,
    pub files: &'static [File],
}

const fn file(name: &'static str, seconds: i64) -> File {
    File {
        name,
        start: START + seconds * SECOND,
    }
}

pub const LOGS: [Log; 3] = [
    Log {
        name: "checkout-api",
        format: "JSON",
        files: &[
            file("checkout-api.log.3", 0),
            file("checkout-api.log.2", 3_900),
            file("checkout-api.log.1", 8_400),
            file("checkout-api.log", 13_260),
        ],
    },
    Log {
        name: "payments",
        format: "Logfmt",
        files: &[file("payments.log.1", 0), file("payments.log", 10_080)],
    },
    Log {
        name: "syslog",
        format: "Syslog",
        files: &[file("syslog.1", 0), file("syslog", 7_200)],
    },
];

pub struct Generator {
    seed: u64,
    next_id: u128,
    at: Millis,
}

impl Generator {
    pub fn new() -> Self {
        Self {
            seed: 7,
            next_id: 0,
            at: START + 4 * SECOND,
        }
    }

    fn unit(&mut self) -> f64 {
        self.seed = self.seed * 16_807 % 2_147_483_647;
        self.seed as f64 / 2_147_483_647.0
    }

    fn between(&mut self, low: i64, high: i64) -> i64 {
        low + (self.unit() * (high - low + 1) as f64) as i64
    }

    pub fn history(&mut self) -> Vec<LogLine> {
        let mut lines = Vec::new();
        while self.at < START + LENGTH {
            let line = self.line();
            let pace = if Self::incident(self.at) { 4.0 } else { 11.0 };
            self.at += ((-self.unit().ln() * pace + 0.4) * SECOND as f64) as Millis;
            lines.push(line);
        }
        lines
    }

    pub fn next(&mut self) -> LogLine {
        self.at += 2 * SECOND;
        self.line()
    }

    fn incident(at: Millis) -> bool {
        (14_760..15_300).contains(&((at - START) / SECOND))
    }

    fn line(&mut self) -> LogLine {
        let bad = Self::incident(self.at);
        let roll = self.unit();
        let pick = self.unit();
        let limit = |usual: f64, during: f64| roll < if bad { during } else { usual };
        let (log, level, message, fields): (usize, &str, &str, Vec<(&str, String)>) = if pick < 0.5
        {
            let order = self.between(88_100, 88_990).to_string();
            if limit(0.015, 0.38) {
                (
                    0,
                    "error",
                    "payment gateway timed out",
                    vec![
                        ("order", order),
                        ("gateway", "north".into()),
                        ("ms", "30000".into()),
                    ],
                )
            } else if limit(0.07, 0.62) {
                (
                    0,
                    "warn",
                    "payment gateway slow",
                    vec![
                        ("order", order),
                        ("gateway", "north".into()),
                        ("ms", self.between(4_000, 19_000).to_string()),
                    ],
                )
            } else if roll < 0.8 {
                let gateway = if self.unit() < 0.5 { "north" } else { "south" };
                (
                    0,
                    "info",
                    "payment authorized",
                    vec![
                        ("order", order),
                        ("gateway", gateway.into()),
                        ("ms", self.between(90, 480).to_string()),
                    ],
                )
            } else {
                (
                    0,
                    "debug",
                    "price cache hit",
                    vec![
                        ("cart", format!("c{}", self.between(2_000, 9_900))),
                        ("items", self.between(1, 9).to_string()),
                    ],
                )
            }
        } else if pick < 0.82 {
            let job = format!("capture-{}", self.between(410, 990));
            if limit(0.02, 0.3) {
                (
                    1,
                    "error",
                    "job failed",
                    vec![
                        ("job", job),
                        ("attempt", "3".into()),
                        ("reason", "gateway_timeout".into()),
                    ],
                )
            } else if limit(0.08, 0.6) {
                (
                    1,
                    "warn",
                    "retry scheduled",
                    vec![
                        ("job", job),
                        ("attempt", "2".into()),
                        ("wait", "15s".into()),
                    ],
                )
            } else {
                (
                    1,
                    "info",
                    "job finished",
                    vec![
                        ("job", job),
                        ("took", format!("{}ms", self.between(40, 900))),
                    ],
                )
            }
        } else if bad && roll < 0.4 {
            (
                2,
                "warn",
                "possible SYN flooding on port 8080",
                vec![("process", "kernel".into()), ("host", "prod-web-02".into())],
            )
        } else if roll < 0.55 {
            let pid = self.between(2_000, 9_000).to_string();
            (
                2,
                "info",
                "Accepted publickey for deploy from 10.0.4.17",
                vec![
                    ("process", "sshd".into()),
                    ("pid", pid),
                    ("host", "prod-web-02".into()),
                ],
            )
        } else {
            (
                2,
                "info",
                "Started session cleanup",
                vec![
                    ("process", "systemd".into()),
                    ("pid", "1".into()),
                    ("host", "prod-web-02".into()),
                ],
            )
        };
        let source = &LOGS[log];
        let file = source
            .files
            .iter()
            .rfind(|file| file.start <= self.at)
            .unwrap_or(&source.files[0]);
        let stamp = Clock::UTC.date_time(self.at).replace(' ', "T");
        let severity = match level {
            "debug" => 10,
            "info" => 20,
            "warn" => 30,
            _ => 40,
        };
        let raw = match log {
            0 => {
                let extra: String = fields
                    .iter()
                    .map(|(k, v)| {
                        if matches!(*k, "ms" | "items") {
                            format!(",\"{k}\":{v}")
                        } else {
                            format!(",\"{k}\":\"{v}\"")
                        }
                    })
                    .collect();
                format!("{{\"ts\":\"{stamp}Z\",\"level\":{severity},\"msg\":\"{message}\"{extra}}}")
            }
            1 => {
                let extra: String = fields.iter().map(|(k, v)| format!(" {k}={v}")).collect();
                format!("ts={stamp}Z level={level} msg=\"{message}\"{extra}")
            }
            _ => {
                let pid = fields
                    .iter()
                    .find(|(k, _)| *k == "pid")
                    .map(|(_, v)| format!("[{v}]"))
                    .unwrap_or_default();
                format!(
                    "Dec 22 {} prod-web-02 {}{pid}: {message}",
                    Clock::UTC.time(self.at),
                    fields[0].1
                )
            }
        };
        let id = self.next_id;
        self.next_id += 1;
        LogLine {
            id,
            at: self.at,
            severity: Some(if log == 0 {
                Severity::Number(severity)
            } else {
                Severity::Name(level.into())
            }),
            source: source.name.into(),
            file: file.name.into(),
            message: message.into(),
            fields: fields
                .into_iter()
                .map(|(k, v)| (k.into(), v.into()))
                .collect(),
            raw: raw.into(),
        }
    }
}
