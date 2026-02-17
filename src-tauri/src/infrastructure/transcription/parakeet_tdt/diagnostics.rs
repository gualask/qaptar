use super::types::DecodeStats;
use super::vocab::Vocabulary;

pub(crate) struct WarningContext<'a> {
    pub language_hint: Option<&'a str>,
    pub text: &'a str,
    pub token_count: usize,
    pub features_len: i64,
    pub encoder_input_len: i64,
    pub encoder_len: i64,
    pub stats: DecodeStats,
    pub vocab: &'a Vocabulary,
}

pub(crate) fn build_warnings(ctx: WarningContext<'_>) -> Vec<String> {
    let mut warnings = Vec::new();
    if ctx.language_hint.is_some_and(|v| !v.trim().is_empty()) {
        warnings.push(
            "Parakeet TDT ignores explicit language hints; model language is auto-detected."
                .to_string(),
        );
    }
    let trimmed = ctx.text.trim();
    let is_punct_only = !trimmed.is_empty() && !trimmed.chars().any(|c| c.is_alphanumeric());
    let is_suspicious_short = ctx.features_len >= 300 && ctx.token_count <= 2 && is_punct_only;

    let (alnum_count, non_space_non_alnum_count, total_non_space) = {
        let mut alnum = 0usize;
        let mut other = 0usize;
        let mut total = 0usize;
        for ch in trimmed.chars() {
            if ch.is_whitespace() {
                continue;
            }
            total = total.saturating_add(1);
            if ch.is_alphanumeric() {
                alnum = alnum.saturating_add(1);
            } else {
                other = other.saturating_add(1);
            }
        }
        (alnum, other, total)
    };
    let is_punct_dominated_long = ctx.features_len >= 300
        && ctx.token_count >= 10
        && alnum_count <= 2
        && non_space_non_alnum_count >= 10
        && total_non_space > 0
        && (non_space_non_alnum_count as f32 / total_non_space as f32) >= 0.80;

    if trimmed.is_empty() || is_suspicious_short || is_punct_dominated_long {
        let blank_ratio = if ctx.stats.decode_steps == 0 {
            0.0
        } else {
            ctx.stats.blank_top_count as f32 / ctx.stats.decode_steps as f32
        };
        let top_non_blank = ctx
            .stats
            .top_non_blank_id
            .and_then(|id| ctx.vocab.id_to_text(id).map(|t| (id, t.to_string())))
            .map(|(id, token)| format!("{id}:{token}"))
            .unwrap_or_else(|| "none".to_string());
        let first_non_blank_step = ctx
            .stats
            .first_non_blank_step
            .map(|v| v.to_string())
            .unwrap_or_else(|| "none".to_string());
        let layout = if ctx.stats.encoder_meta.transposed {
            "bdt_to_btd"
        } else {
            "btd"
        };
        let targets_kind = match ctx.stats.decoder_contract.targets_kind {
            super::types::IntTensorKind::I32 => "i32",
            super::types::IntTensorKind::I64 => "i64",
        };
        let target_length_kind = match ctx.stats.decoder_contract.target_length_kind {
            super::types::IntTensorKind::I32 => "i32",
            super::types::IntTensorKind::I64 => "i64",
        };
        let kind = if trimmed.is_empty() {
            "empty"
        } else if is_suspicious_short {
            "punct_short"
        } else {
            "punct_dominated"
        };
        warnings.push(format!(
            "Parakeet TDT produced a suspicious transcript for this chunk (kind={kind}, tokens_emitted={}, features_len={}, encoder_input_len={}, encoder_len={}, vocab_size={}, blank_id={}, init_token_id={}, logits_len={}, duration_logits_len={}, first_step_blank_logit={:?}, first_step_best_non_blank={:?}, first_step_blank_margin={:?}, decode_time_steps={}, decoder_steps={}, blank_top_ratio={:.3}, first_non_blank_step={}, top_non_blank={}, top_non_blank_count={}, preprocess=manual, targets_dtype={}, target_length_dtype={}, state_shape={:?}, encoder_raw_shape={:?}, encoder_norm_shape={:?}, encoder_layout={}).",
            ctx.token_count,
            ctx.features_len,
            ctx.encoder_input_len,
            ctx.encoder_len,
            ctx.stats.vocab_size,
            ctx.stats.blank_id,
            ctx.stats.init_token_id,
            ctx.stats.logits_len,
            ctx.stats.duration_logits_len,
            ctx.stats.first_step_blank_logit,
            ctx.stats
                .first_step_best_non_blank_id
                .map(|id| (id, ctx.vocab.id_to_text(id).unwrap_or("?").to_string(), ctx.stats.first_step_best_non_blank_logit)),
            ctx.stats.first_step_blank_margin,
            ctx.stats.decode_time_steps,
            ctx.stats.decode_steps,
            blank_ratio,
            first_non_blank_step,
            top_non_blank,
            ctx.stats.top_non_blank_count,
            targets_kind,
            target_length_kind,
            ctx.stats.decoder_contract.state_shape,
            ctx.stats.encoder_meta.raw_shape,
            ctx.stats.encoder_meta.normalized_shape,
            layout
        ));
    }
    warnings
}
