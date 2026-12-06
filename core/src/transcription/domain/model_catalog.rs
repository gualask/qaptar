//! The Parakeet v3 files Qaptar runs, and how to tell them among files found
//! on the computer: by size and blake3 hash, never by name, except for the
//! FP32 encoder's data, which its `.onnx` names.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::transcription::domain::{ModelRef, ParakeetResolvedPrecision};

/// The repository the files come from, at the commit they were hashed at.
pub const MODEL_REPO_ID: &str = "istupakov/parakeet-tdt-0.6b-v3-onnx";
pub const MODEL_COMMIT: &str = "8f23f0c03c8761650bdb5b40aaf3e40d2c15f1ce";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelFileRole {
    Encoder,
    /// The FP32 encoder's weights, which it loads by this file's name from
    /// its own folder.
    EncoderData,
    Decoder,
    Vocab,
}

#[derive(Debug)]
pub struct CatalogFile {
    pub role: ModelFileRole,
    /// The name in the repository.
    pub name: &'static str,
    pub size: u64,
    pub blake3: &'static str,
}

/// A variant of the model: the files one precision needs.
#[derive(Debug)]
pub struct ModelVariant {
    pub precision: ParakeetResolvedPrecision,
    pub files: &'static [CatalogFile],
}

impl ModelVariant {
    pub fn total_size(&self) -> u64 {
        self.files.iter().map(|file| file.size).sum()
    }
}

const DECODER: CatalogFile = CatalogFile {
    role: ModelFileRole::Decoder,
    name: "decoder_joint-model.onnx",
    size: 72_520_893,
    blake3: "fe7092ab4e4f39d0d2baff5eed6ffffce8289e5f7f4b8092c02ea907a2ec5442",
};

const VOCAB: CatalogFile = CatalogFile {
    role: ModelFileRole::Vocab,
    name: "vocab.txt",
    size: 93_939,
    blake3: "2609f23eb2e123e568f7bfa26ca772c053856733a255a95080cde91cd1af2bbc",
};

pub const MODEL_VARIANTS: [ModelVariant; 2] = [
    ModelVariant {
        precision: ParakeetResolvedPrecision::Balanced,
        files: &[
            CatalogFile {
                role: ModelFileRole::Encoder,
                name: "encoder-model.int8.onnx",
                size: 652_183_999,
                blake3: "7e3a439e12c51a80242135b1bc5c4237fd2907ad5df4a83d6cd1663e2408c9c5",
            },
            DECODER,
            VOCAB,
        ],
    },
    ModelVariant {
        precision: ParakeetResolvedPrecision::Quality,
        files: &[
            CatalogFile {
                role: ModelFileRole::Encoder,
                name: "encoder-model.onnx",
                size: 41_770_866,
                blake3: "4b94ddcc035bf4575fac1d6e32f8310f9d8305e12434154f77992e69e5938a11",
            },
            CatalogFile {
                role: ModelFileRole::EncoderData,
                name: "encoder-model.onnx.data",
                size: 2_435_420_160,
                blake3: "c6bf43ff4a907b98633e6450b136c336f5c9a61b173dda7f3aebe8b6735b03a0",
            },
            DECODER,
            VOCAB,
        ],
    },
];

/// Whether a run's model is the one in the catalog. The catalog pins the
/// commit, so a run names the repository alone, with no revision.
pub fn is_catalog_model(model: &ModelRef) -> bool {
    model.repo_id.trim() == MODEL_REPO_ID
        && model
            .revision
            .as_deref()
            .is_none_or(|revision| revision.trim().is_empty())
}

pub fn model_variant(precision: ParakeetResolvedPrecision) -> &'static ModelVariant {
    MODEL_VARIANTS
        .iter()
        .find(|variant| variant.precision == precision)
        .expect("every precision has a variant")
}

/// Where a variant's files are. The FP32 encoder's data has no path of its
/// own: it sits next to the encoder, under its catalog name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParakeetModelFiles {
    pub encoder: PathBuf,
    pub decoder: PathBuf,
    pub vocab: PathBuf,
}

impl ParakeetModelFiles {
    pub fn path(&self, file: &CatalogFile) -> PathBuf {
        match file.role {
            ModelFileRole::Encoder => self.encoder.clone(),
            ModelFileRole::EncoderData => self.encoder.with_file_name(file.name),
            ModelFileRole::Decoder => self.decoder.clone(),
            ModelFileRole::Vocab => self.vocab.clone(),
        }
    }
}

/// A file found on the computer, with its blake3 hash in hex.
#[derive(Debug, Clone)]
pub struct HashedFile {
    pub path: PathBuf,
    pub blake3: String,
}

/// The sizes worth hashing: a file of any other size is none of the model's.
pub fn catalog_sizes() -> Vec<u64> {
    let mut sizes: Vec<u64> = MODEL_VARIANTS
        .iter()
        .flat_map(|variant| variant.files.iter().map(|file| file.size))
        .collect();
    sizes.sort_unstable();
    sizes.dedup();
    sizes
}

/// The variants `found` holds whole, with where their files are.
pub fn match_variants(
    found: &[HashedFile],
) -> Vec<(ParakeetResolvedPrecision, ParakeetModelFiles)> {
    MODEL_VARIANTS
        .iter()
        .filter_map(|variant| Some((variant.precision, match_variant(variant, found)?)))
        .collect()
}

fn match_variant(variant: &ModelVariant, found: &[HashedFile]) -> Option<ParakeetModelFiles> {
    let file = |role| variant.files.iter().find(|file| file.role == role);
    let first = |role| Some(with_hash(found, file(role)?).next()?.path.clone());

    let encoder_file = file(ModelFileRole::Encoder)?;
    let mut encoders = with_hash(found, encoder_file).map(|encoder| &encoder.path);
    let encoder = match file(ModelFileRole::EncoderData) {
        None => encoders.next()?,
        Some(data) => encoders.find(|encoder| has_data_beside(encoder, data, found))?,
    };
    Some(ParakeetModelFiles {
        encoder: encoder.clone(),
        decoder: first(ModelFileRole::Decoder)?,
        vocab: first(ModelFileRole::Vocab)?,
    })
}

fn with_hash<'a>(
    found: &'a [HashedFile],
    file: &'a CatalogFile,
) -> impl Iterator<Item = &'a HashedFile> {
    found
        .iter()
        .filter(|candidate| candidate.blake3 == file.blake3)
}

fn has_data_beside(encoder: &Path, data: &CatalogFile, found: &[HashedFile]) -> bool {
    let expected = encoder.with_file_name(data.name);
    found
        .iter()
        .any(|file| file.blake3 == data.blake3 && file.path == expected)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(path: &str, file: &CatalogFile) -> HashedFile {
        HashedFile {
            path: PathBuf::from(path),
            blake3: file.blake3.to_string(),
        }
    }

    fn balanced() -> &'static [CatalogFile] {
        model_variant(ParakeetResolvedPrecision::Balanced).files
    }

    fn quality() -> &'static [CatalogFile] {
        model_variant(ParakeetResolvedPrecision::Quality).files
    }

    #[test]
    fn renamed_files_are_found_by_their_hash() {
        let files = [
            found("a/enc.bin", &balanced()[0]),
            found("b/dec.bin", &DECODER),
            found("c/tokens.txt", &VOCAB),
        ];

        assert_eq!(
            match_variants(&files),
            vec![(
                ParakeetResolvedPrecision::Balanced,
                ParakeetModelFiles {
                    encoder: "a/enc.bin".into(),
                    decoder: "b/dec.bin".into(),
                    vocab: "c/tokens.txt".into(),
                }
            )]
        );
    }

    #[test]
    fn a_file_with_another_hash_does_not_count() {
        let mut vocab = found("vocab.txt", &VOCAB);
        vocab.blake3 = "0".repeat(64);
        let files = [found("enc", &balanced()[0]), found("dec", &DECODER), vocab];

        assert!(match_variants(&files).is_empty());
    }

    #[test]
    fn the_fp32_data_must_sit_beside_its_encoder_under_its_name() {
        let base = [found("m/dec", &DECODER), found("m/vocab", &VOCAB)];
        let with = |extra: &[HashedFile]| {
            let mut files = base.to_vec();
            files.extend_from_slice(extra);
            match_variants(&files)
        };

        let beside = with(&[
            found("m/enc.onnx", &quality()[0]),
            found("m/encoder-model.onnx.data", &quality()[1]),
        ]);
        assert_eq!(beside.len(), 1);
        assert_eq!(beside[0].0, ParakeetResolvedPrecision::Quality);
        assert_eq!(beside[0].1.encoder, PathBuf::from("m/enc.onnx"));

        let renamed_data = with(&[
            found("m/enc.onnx", &quality()[0]),
            found("m/weights.data", &quality()[1]),
        ]);
        assert!(renamed_data.is_empty());

        let elsewhere = with(&[
            found("m/enc.onnx", &quality()[0]),
            found("other/encoder-model.onnx.data", &quality()[1]),
        ]);
        assert!(elsewhere.is_empty());
    }

    #[test]
    fn of_two_encoder_copies_the_one_with_its_data_is_used() {
        let files = [
            found("blobs/98a7", &quality()[0]),
            found("snap/encoder-model.onnx", &quality()[0]),
            found("snap/encoder-model.onnx.data", &quality()[1]),
            found("snap/dec", &DECODER),
            found("snap/vocab", &VOCAB),
        ];

        let matched = match_variants(&files);

        assert_eq!(
            matched[0].1.encoder,
            PathBuf::from("snap/encoder-model.onnx")
        );
    }

    #[test]
    fn the_data_path_follows_the_encoder() {
        let files = ParakeetModelFiles {
            encoder: "m/enc.onnx".into(),
            decoder: "m/dec".into(),
            vocab: "m/vocab".into(),
        };
        assert_eq!(
            files.path(&quality()[1]),
            PathBuf::from("m/encoder-model.onnx.data")
        );
    }

    #[test]
    fn a_run_names_the_catalog_model_by_its_repository_alone() {
        let model = |repo_id: &str, revision: Option<&str>| ModelRef {
            repo_id: repo_id.into(),
            revision: revision.map(Into::into),
        };

        assert!(is_catalog_model(&model(MODEL_REPO_ID, None)));
        assert!(is_catalog_model(&model(
            &format!(" {MODEL_REPO_ID} "),
            Some(" ")
        )));
        assert!(!is_catalog_model(&model(MODEL_REPO_ID, Some("main"))));
        assert!(!is_catalog_model(&model("other/model", None)));
    }

    #[test]
    fn sizes_and_hashes_tell_every_file_apart() {
        let sizes = catalog_sizes();
        assert_eq!(sizes.len(), 5);
        for variant in &MODEL_VARIANTS {
            assert!(variant.files.iter().all(|f| f.blake3.len() == 64));
        }
        assert_eq!(
            model_variant(ParakeetResolvedPrecision::Balanced).total_size(),
            652_183_999 + 72_520_893 + 93_939
        );
    }
}
