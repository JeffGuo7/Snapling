//! This enum is the entire document-mutation authority. It deliberately has
//! no path, navigation, save, network, process or microphone action.
use super::{Result, visible};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum Step {
    Trim {
        #[serde(default)]
        column: Option<String>,
    },
    Fill {
        column: String,
        value: String,
    },
    Assign {
        column: String,
        value: String,
    },
    /// Introduce a new literal column. Never used implicitly for an
    /// unrecognised column name, including in planner output.
    AddColumn {
        column: String,
        value: String,
    },
    /// Change exactly one full-key match. A duplicate or missing key is an
    /// error for the entire transaction, not an instruction to update all.
    Match {
        key: String,
        equals: String,
        column: String,
        value: String,
    },
    /// A single, explicitly reviewed local join against a different visible
    /// sheet of the same workbook. Headers must exist on both sides.
    Lookup {
        sheet: String,
        key: String,
        columns: Vec<String>,
    },
    Set {
        column: String,
        row: u32,
        value: String,
    },
    Replace {
        column: String,
        from: String,
        to: String,
    },
    Calculate {
        column: String,
        expression: String,
    },
    Shipping {
        column: String,
        expression: String,
        base: String,
        threshold: String,
    },
    Duplicates {
        column: String,
        source: String,
        label: String,
    },
    Extension {
        id: String,
        column: String,
        inputs: [String; 2],
    },
}

pub const MAX_ACTIONS: usize = 8;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub steps: Vec<Step>,
}

pub fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && visible(name, 192) && !name.contains(['\n', '\t', '\r'])
}

impl Step {
    pub fn target(&self) -> Option<&str> {
        match self {
            Self::Trim { column } => column.as_deref(),
            Self::Lookup { .. } => None,
            Self::Fill { column, .. }
            | Self::Assign { column, .. }
            | Self::Replace { column, .. }
            | Self::Set { column, .. }
            | Self::Match { column, .. }
            | Self::AddColumn { column, .. }
            | Self::Calculate { column, .. }
            | Self::Shipping { column, .. }
            | Self::Duplicates { column, .. }
            | Self::Extension { column, .. } => Some(column),
        }
    }
    pub fn derived(&self) -> bool {
        matches!(
            self,
            Self::Calculate { .. }
                | Self::Shipping { .. }
                | Self::Duplicates { .. }
                | Self::Extension { .. }
        )
    }
    pub fn validate(&self) -> Result<()> {
        if self.target().is_some_and(|s| !valid_name(s)) {
            return Err("column");
        }
        let ok = match self {
            Self::Trim { .. } => true,
            Self::Lookup {
                sheet,
                key,
                columns,
            } => {
                let field = |s: &str| valid_name(s) && !s.trim().starts_with('@');
                valid_name(sheet)
                    && field(key)
                    && (1..=8).contains(&columns.len())
                    && columns.iter().enumerate().all(|(i, c)| {
                        field(c)
                            && !key.trim().eq_ignore_ascii_case(c.trim())
                            && columns[..i]
                                .iter()
                                .all(|prev| !prev.trim().eq_ignore_ascii_case(c.trim()))
                    })
            }
            Self::Set { row, value, .. } => *row > 0 && visible(value, 4096),
            Self::Match {
                key, equals, value, ..
            } => {
                valid_name(key)
                    && !equals.trim().is_empty()
                    && visible(equals, 512)
                    && visible(value, 4096)
            }
            Self::Fill { value, .. }
            | Self::Assign { value, .. }
            | Self::AddColumn { value, .. } => !value.trim().is_empty() && visible(value, 1024),
            Self::Replace { from, to, .. } => {
                !from.is_empty() && visible(from, 256) && visible(to, 256)
            }
            Self::Calculate { expression, .. } => visible(expression, 512),
            Self::Shipping {
                expression,
                base,
                threshold,
                ..
            } => visible(expression, 512) && visible(base, 32) && visible(threshold, 32),
            Self::Duplicates { source, label, .. } => valid_name(source) && valid_name(label),
            Self::Extension { id, inputs, .. } => {
                valid_name(id) && inputs.iter().all(|s| valid_name(s))
            }
        };
        if ok { Ok(()) } else { Err("invalid") }
    }
}
impl Plan {
    pub fn parse(s: &str) -> Result<Self> {
        if !visible(s, 16_384) {
            return Err("invalid");
        }
        let p: Self = serde_json::from_str(s).map_err(|_| "invalid")?;
        p.validate()?;
        Ok(p)
    }
    pub fn validate(&self) -> Result<()> {
        if self.steps.is_empty() || self.steps.len() > MAX_ACTIONS {
            return Err("steps");
        }
        for step in &self.steps {
            if self.steps.len() != 1 && matches!(step, Step::Lookup { .. }) {
                return Err("steps");
            }
            step.validate()?;
        }
        Ok(())
    }
    pub fn single(step: Step) -> Self {
        Self { steps: vec![step] }
    }
}
