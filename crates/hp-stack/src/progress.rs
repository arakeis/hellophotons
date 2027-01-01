use hp_core::UiMessage;
use serde::Serialize;

use crate::Result;

pub type Progress<'a> = dyn Fn(ProgressEvent<'_>) -> Result<()> + Sync + 'a;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    Folders,
    Inventory,
    MasterSources,
    Masters,
    Median,
    Measure,
    Align,
    Resume,
    Cosmetic,
    Project,
    Debayer,
    Integrate,
    Report,
    Write,
    Verify,
}

impl Stage {
    pub fn legacy(self) -> &'static str {
        match self {
            Self::Folders => "Dossiers",
            Self::Inventory => "Inventaire",
            Self::MasterSources => "Sources du master",
            Self::Masters => "Masters",
            Self::Median => "Médiane",
            Self::Measure => "Mesures",
            Self::Align => "Alignement",
            Self::Resume => "Reprise",
            Self::Cosmetic => "Pixels défectueux",
            Self::Project => "Projection",
            Self::Debayer => "Debayering",
            Self::Integrate => "Intégration",
            Self::Report => "Bilan",
            Self::Write => "Écriture",
            Self::Verify => "Vérification",
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent<'a> {
    pub stage_code: Stage,
    pub n: usize,
    pub total: usize,
    #[serde(skip)]
    pub legacy: String,
    #[serde(flatten)]
    pub data: ProgressData<'a>,
}

#[derive(Serialize)]
#[serde(tag = "messageKind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ProgressData<'a> {
    Folder {
        path: &'a str,
    },
    Frame {
        frame_name: String,
        frame_hash: &'a str,
    },
    Inventory {
        file_name: Option<&'a str>,
        counts: [usize; 7],
        source: usize,
        elapsed_ms: f64,
    },
    Channel {
        channel: Channel,
        percent: usize,
    },
    Notice {
        notice: UiMessage,
    },
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Channel {
    Red,
    Green,
    Blue,
    Field,
}

impl Channel {
    pub fn legacy(self) -> &'static str {
        match self {
            Self::Red => "Canal rouge",
            Self::Green => "Canal vert",
            Self::Blue => "Canal bleu",
            Self::Field => "Champ",
        }
    }
}

impl<'a> ProgressEvent<'a> {
    pub fn new(stage_code: Stage, n: usize, total: usize, legacy: String, data: ProgressData<'a>) -> Self {
        Self {
            stage_code,
            n,
            total,
            legacy,
            data,
        }
    }

    pub fn frame(stage: Stage, n: usize, total: usize, f: &'a crate::Frame) -> Self {
        let name = f.name();
        Self::new(
            stage,
            n,
            total,
            name.clone(),
            ProgressData::Frame {
                frame_name: name,
                frame_hash: &f.hash,
            },
        )
    }

    pub fn notice(stage: Stage, n: usize, total: usize, notice: UiMessage) -> Self {
        Self::new(stage, n, total, notice.to_string(), ProgressData::Notice { notice })
    }

    pub fn inventory(
        n: usize,
        total: usize,
        file_name: Option<&'a str>,
        counts: [usize; 7],
        source: usize,
        elapsed: std::time::Duration,
    ) -> Self {
        let tally = counts.map(|n| n.to_string()).join(",");
        let legacy = format!("{}\t{tally}", file_name.unwrap_or("Analyse terminée"));
        Self::new(
            Stage::Inventory,
            n,
            total,
            legacy,
            ProgressData::Inventory {
                file_name,
                counts,
                source,
                elapsed_ms: elapsed.as_secs_f64() * 1000.,
            },
        )
    }
}
