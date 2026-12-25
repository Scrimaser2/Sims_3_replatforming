//! Headless CLI argument and worker-configuration boundary (extracted
//! from the binary root; behavior-preserving, REPO-05 step 1).

/// Boolean scenario flags accepted by the headless binary.
pub(crate) const BOOLEAN_FLAGS: &[&str] = &[
    "--autonomy-alpha",
    "--beta-autonomy",
    "--autonomous-mortality",
    "--joined-generational-risk",
    "--autonomous-society",
    "--generational-gameplay-balance",
    "--cross-lot-navigation",
    "--autonomous-remote-social",
    "--generational-concurrency-worker",
    "--generational-concurrency",
    "--generational-gui",
    "--demographic-positive-cohort",
    "--demographic-characterization",
    "--autonomous-century",
    "--story-progression-risk",
    "--birth-risk",
    "--birth-residual-risk",
    "--household-risk",
    "--family-formation-risk",
    "--generational-risk",
    "--death-estate-risk",
    "--career-risk",
    "--career-economy-alpha",
    "--aging-story-alpha",
    "--integrated-alpha-day",
    "--household-routine-alpha",
    "--relationship-risk",
    "--playable-session",
    "--m1-day",
    "--society-activation",
];

pub(crate) const USAGE: &str = "\
Usage: replatform-headless [FLAG]...

Runs the deterministic default scenario when no flag is given.

Flags:
  --save-load-alpha <save-root>     Playable save/load alpha against <save-root>.
  --autonomy-alpha                  Needs/traits/emotions autonomy alpha.
  --beta-autonomy                   TASK-088 workload B: 5 seeds x 30 days.
  --autonomous-mortality            Autonomous mortality characterization.
  --joined-generational-risk        Joined generational continuation scenario.
  --autonomous-society              Autonomous society characterization.
  --generational-gameplay-balance   Gameplay balance characterization.
  --cross-lot-navigation            Cross-lot navigation evidence.
  --autonomous-remote-social        Autonomous remote social scenario.
  --generational-concurrency-worker
                                    Storage concurrency worker; reads
                                    REPLATFORM_CONCURRENCY_ROOT, REPLATFORM_CONCURRENCY_SEED and
                                    REPLATFORM_CONCURRENCY_TICK from the environment.
  --generational-concurrency       Generational storage concurrency evidence.
  --generational-gui               Generational GUI boundary report.
  --demographic-positive-cohort    Positive demographic cohort fixture.
  --demographic-characterization   Demographic characterization diagnostics.
  --autonomous-century             Autonomous century scenario.
  --story-progression-risk         Story progression characterization.
  --birth-risk                     Birth risk scenario.
  --birth-residual-risk            Birth residual risk scenario.
  --household-risk                 Household risk scenario.
  --family-formation-risk          Family formation risk scenario.
  --generational-risk              Generational risk scenario.
  --death-estate-risk              Death/estate risk scenario.
  --career-risk                    Career risk scenario.
  --career-economy-alpha           Career/economy alpha scenario.
  --aging-story-alpha              Aging/story household continuation.
  --integrated-alpha-day           Integrated alpha day.
  --household-routine-alpha        Household routine alpha.
  --relationship-risk              Relationship risk scenario.
  --playable-session               One game day through the app-owned playable session (shared with the GUI path).
  --m1-day                         M1 milestone acceptance: one playable game day with the M1 manifest and gate.
  --society-activation             TASK-128 society activation/equivalence matrix (default 30 days; opt-in and heavy).
  --society-activation-ticks <n>   Bounded society-activation matrix (debug suite); overrides the tick count.
  --help                           Print this help and exit.";

/// Typed command-line validation failure; it is printed before the usage text.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum CliError {
    MissingValue {
        flag: &'static str,
    },
    InvalidValue {
        flag: &'static str,
        value: String,
        expected: &'static str,
    },
    UnknownArgument(String),
}

impl std::fmt::Display for CliError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingValue { flag } => write!(formatter, "{flag} requires a value"),
            Self::InvalidValue {
                flag,
                value,
                expected,
            } => write!(
                formatter,
                "invalid {flag} value {value:?}: expected {expected}"
            ),
            Self::UnknownArgument(argument) => write!(formatter, "unknown argument: {argument}"),
        }
    }
}

/// Rejects unknown flags and malformed flag values before any scenario runs.
pub(crate) fn validate_arguments(arguments: &[String]) -> Result<(), CliError> {
    let mut index = 0;
    while let Some(argument) = arguments.get(index) {
        match argument.as_str() {
            "--save-load-alpha" => {
                let Some(value) = arguments.get(index + 1) else {
                    return Err(CliError::MissingValue {
                        flag: "--save-load-alpha",
                    });
                };
                if value.is_empty() || value.starts_with('-') {
                    return Err(CliError::InvalidValue {
                        flag: "--save-load-alpha",
                        value: value.clone(),
                        expected: "a save directory path",
                    });
                }
                index += 2;
            }
            "--help" => index += 1,
            "--society-activation-ticks" => {
                let Some(value) = arguments.get(index + 1) else {
                    return Err(CliError::MissingValue {
                        flag: "--society-activation-ticks",
                    });
                };
                if value.is_empty() || value.parse::<u64>().is_err() {
                    return Err(CliError::InvalidValue {
                        flag: "--society-activation-ticks",
                        value: value.clone(),
                        expected: "a positive tick count",
                    });
                }
                index += 2;
            }
            known if BOOLEAN_FLAGS.contains(&known) => index += 1,
            unknown => return Err(CliError::UnknownArgument(unknown.to_owned())),
        }
    }
    Ok(())
}

/// Environment configuration required by the concurrency worker subprocess.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct ConcurrencyWorkerConfig {
    pub(crate) root: std::path::PathBuf,
    pub(crate) seed: u64,
    pub(crate) tick: u64,
}

/// Typed failure while reading the concurrency worker environment.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum ConcurrencyWorkerConfigError {
    Missing {
        variable: &'static str,
    },
    Invalid {
        variable: &'static str,
        value: String,
    },
}

impl std::fmt::Display for ConcurrencyWorkerConfigError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing { variable } => {
                write!(formatter, "missing environment variable {variable}")
            }
            Self::Invalid { variable, value } => write!(
                formatter,
                "invalid {variable} value {value:?}: expected an unsigned integer"
            ),
        }
    }
}

pub(crate) fn read_concurrency_worker_config(
    mut variable: impl FnMut(&str) -> Option<String>,
) -> Result<ConcurrencyWorkerConfig, ConcurrencyWorkerConfigError> {
    let root =
        variable("REPLATFORM_CONCURRENCY_ROOT").ok_or(ConcurrencyWorkerConfigError::Missing {
            variable: "REPLATFORM_CONCURRENCY_ROOT",
        })?;
    if root.is_empty() {
        return Err(ConcurrencyWorkerConfigError::Invalid {
            variable: "REPLATFORM_CONCURRENCY_ROOT",
            value: root,
        });
    }
    let seed = parse_concurrency_value(&mut variable, "REPLATFORM_CONCURRENCY_SEED")?;
    let tick = parse_concurrency_value(&mut variable, "REPLATFORM_CONCURRENCY_TICK")?;
    Ok(ConcurrencyWorkerConfig {
        root: root.into(),
        seed,
        tick,
    })
}

fn parse_concurrency_value(
    variable: &mut impl FnMut(&str) -> Option<String>,
    name: &'static str,
) -> Result<u64, ConcurrencyWorkerConfigError> {
    let value = variable(name).ok_or(ConcurrencyWorkerConfigError::Missing { variable: name })?;
    value
        .parse()
        .map_err(|_| ConcurrencyWorkerConfigError::Invalid {
            variable: name,
            value,
        })
}
