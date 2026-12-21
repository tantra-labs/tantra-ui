//! Research dossier view models (tantra-ui plan 0012 / gap 0012).
//!
//! Pure, zero-float projections of a [`tantra_research::ResearchDossier`], shared
//! by the WASM web UI and `tantra-app` (tui). No I/O, no clock.
//!
//! Option payoff geometry leaves `one_sigma` unset because the dossier carries
//! no spot price; callers may apply `PayoffCurveGeometry::with_one_sigma_pct`.

use std::collections::BTreeMap;
use std::fmt;

use crate::charts::PayoffCurveGeometry;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use tantra_core::{OptionsCapitalCheck, OrderSide, SuitabilityVerdict};
use tantra_research::{ResearchDossier, UseCaseKind, VerificationStatus};

use crate::atoms::{Badge, BadgeTone, MetricValue};

/// Errors while projecting a dossier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DossierViewError {
    /// The cash-flow schedule could not be expanded into dates.
    Schedule(String),
    /// A payoff curve could not be converted to chart geometry.
    Payoff(String),
}

impl fmt::Display for DossierViewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Schedule(m) => write!(f, "cash-flow schedule error: {m}"),
            Self::Payoff(m) => write!(f, "payoff geometry error: {m}"),
        }
    }
}

impl std::error::Error for DossierViewError {}

/// Verification receipt seal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationSealViewModel {
    /// Status badge.
    pub badge: Badge,
    /// Whether the dossier is actionable.
    pub actionable: bool,
    /// Receipt id.
    pub receipt_id: String,
    /// Fee schedule id.
    pub fee_schedule_id: String,
    /// As-of timestamp (RFC 3339, IST).
    pub as_of_ist: String,
    /// Backtest run ids.
    pub backtest_run_ids: Vec<String>,
    /// Lakehouse commit sha.
    pub lakehouse_commit_sha: Option<String>,
    /// Capabilities that were unavailable.
    pub unavailable_capabilities: Vec<String>,
}

/// Before/after weight bar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeightBar {
    /// Sector label.
    pub label: String,
    /// Weight before.
    pub before: Decimal,
    /// Weight after.
    pub after: Decimal,
    /// `after - before`.
    pub delta: Decimal,
}

/// Concentration delta panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConcentrationDeltaViewModel {
    /// Before/after metrics.
    pub metrics: Vec<MetricValue>,
    /// Sector weight bars.
    pub sector_bars: Vec<WeightBar>,
    /// Single-point accumulation warnings.
    pub flags: Vec<Badge>,
    /// Overall verdict.
    pub verdict: Badge,
}

/// Options suitability panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OptionsSuitabilityViewModel {
    /// Verdict badge.
    pub verdict: Badge,
    /// Warning or refusal reasons.
    pub reasons: Vec<String>,
    /// Capital and risk metrics.
    pub metrics: Vec<MetricValue>,
}

/// One SIP installment row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SipInstallmentRow {
    /// Date (YYYY-MM-DD).
    pub date: String,
    /// Amount contributed on this date.
    pub amount: Decimal,
    /// Cumulative contribution.
    pub cumulative: Decimal,
}

/// SIP projection panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SipProjectionViewModel {
    /// Summary metrics.
    pub metrics: Vec<MetricValue>,
    /// Installment table.
    pub installments: Vec<SipInstallmentRow>,
    /// Projection fan (contributed and bootstrap percentile paths).
    #[serde(default)]
    pub fan: Vec<FanPointViewModel>,
}

/// One period of the SIP projection fan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FanPointViewModel {
    /// Period date (YYYY-MM-DD).
    pub date: String,
    /// Cumulative contributed amount.
    pub contributed: Decimal,
    /// Bootstrap 10th-percentile value.
    pub p10: Option<Decimal>,
    /// Bootstrap median value.
    pub p50: Option<Decimal>,
    /// Bootstrap 90th-percentile value.
    pub p90: Option<Decimal>,
}

/// Candidate trade row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidateRowViewModel {
    /// Symbol.
    pub symbol: String,
    /// Exchange.
    pub exchange: String,
    /// `BUY` or `SELL`.
    pub side: String,
    /// Entry price.
    pub entry: Decimal,
    /// Initial stop.
    pub stop: Decimal,
    /// Quantity.
    pub quantity: Decimal,
    /// Risk at stake.
    pub risk_at_stake: Decimal,
    /// Reward/risk ratio.
    pub reward_risk: Decimal,
    /// Target portfolio weight.
    pub target_weight: Option<Decimal>,
    /// Sum of estimated fee components.
    pub fees_total: Option<Decimal>,
    /// Rationale.
    pub rationale: String,
    /// Payoff chart geometry.
    pub payoff: Option<PayoffCurveGeometry>,
}

/// Top-level dossier view model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResearchDossierViewModel {
    /// Dossier id.
    pub dossier_id: String,
    /// Use case kind.
    pub use_case: UseCaseKind,
    /// Human label of the use case.
    pub use_case_label: String,
    /// Question asked.
    pub question: String,
    /// Summary.
    pub summary: String,
    /// Verification seal.
    pub seal: VerificationSealViewModel,
    /// Concentration panel.
    pub concentration: Option<ConcentrationDeltaViewModel>,
    /// Options panel.
    pub options: Option<OptionsSuitabilityViewModel>,
    /// SIP panel.
    pub sip: Option<SipProjectionViewModel>,
    /// Candidate rows.
    pub candidates: Vec<CandidateRowViewModel>,
}

fn metric(key: &str, label: &str, value: Decimal, unit: Option<&str>) -> MetricValue {
    let m = MetricValue::new(key, label, value);
    match unit {
        Some(u) => m.with_unit(u),
        None => m,
    }
}

fn seal(d: &ResearchDossier) -> VerificationSealViewModel {
    let r = d.receipt();
    let (tone, label) = match r.status() {
        VerificationStatus::Verified => (BadgeTone::Positive, "Verified"),
        VerificationStatus::PartialUnavailable => (BadgeTone::Warning, "Partially verified"),
        VerificationStatus::UnverifiedRejected => (BadgeTone::Negative, "Unverified"),
    };
    VerificationSealViewModel {
        badge: Badge::new(label, tone),
        actionable: d.is_actionable(),
        receipt_id: r.receipt_id().to_string(),
        fee_schedule_id: r.fee_schedule_id().to_string(),
        as_of_ist: r.as_of_ist().to_rfc3339(),
        backtest_run_ids: r.backtest_run_ids().to_vec(),
        lakehouse_commit_sha: r.lakehouse_commit_sha().map(str::to_string),
        unavailable_capabilities: r.unavailable_capabilities().to_vec(),
    }
}

fn concentration(i: &tantra_research::PortfolioImpactDelta) -> ConcentrationDeltaViewModel {
    let metrics = vec![
        metric("hhi_before", "HHI before", i.hhi_before(), None),
        metric("hhi_after", "HHI after", i.hhi_after(), None),
        metric(
            "effective_n_before",
            "Effective N before",
            i.effective_n_before(),
            None,
        ),
        metric(
            "effective_n_after",
            "Effective N after",
            i.effective_n_after(),
            None,
        ),
        metric(
            "max_weight_before",
            "Max weight before",
            i.max_single_weight_before(),
            None,
        ),
        metric(
            "max_weight_after",
            "Max weight after",
            i.max_single_weight_after(),
            None,
        ),
    ];
    let mut map: BTreeMap<String, (Decimal, Decimal)> = BTreeMap::new();
    for w in i.sector_weights_before() {
        map.entry(w.sector.as_str().to_string()).or_default().0 = w.weight;
    }
    for w in i.sector_weights_after() {
        map.entry(w.sector.as_str().to_string()).or_default().1 = w.weight;
    }
    let mut sector_bars: Vec<WeightBar> = map
        .into_iter()
        .map(|(label, (before, after))| WeightBar {
            label,
            before,
            after,
            delta: after - before,
        })
        .collect();
    sector_bars.sort_by(|a, b| b.after.cmp(&a.after).then_with(|| a.label.cmp(&b.label)));
    let flags = i
        .single_point_accumulation_flags()
        .iter()
        .map(|f| {
            Badge::new(
                format!("{}: {} > {}", f.subject, f.weight_after, f.limit),
                BadgeTone::Warning,
            )
        })
        .collect();
    let verdict = if i.is_concentrating() {
        Badge::new("Adds concentration", BadgeTone::Warning)
    } else {
        Badge::new("Diversifies", BadgeTone::Positive)
    };
    ConcentrationDeltaViewModel {
        metrics,
        sector_bars,
        flags,
        verdict,
    }
}

fn options(o: &OptionsCapitalCheck) -> OptionsSuitabilityViewModel {
    let fmt_reasons = |rs: &[tantra_core::SuitabilityReason]| -> Vec<String> {
        rs.iter()
            .map(|r| format!("{:?}: {}", r.code, r.detail))
            .collect()
    };
    let (verdict, reasons) = match o.verdict() {
        SuitabilityVerdict::Suitable => (Badge::new("Suitable", BadgeTone::Positive), Vec::new()),
        SuitabilityVerdict::Conditional { warnings } => (
            Badge::new("Conditional", BadgeTone::Warning),
            fmt_reasons(warnings),
        ),
        SuitabilityVerdict::Refused { reasons } => (
            Badge::new("Refused", BadgeTone::Negative),
            fmt_reasons(reasons),
        ),
    };
    let metrics = vec![
        metric(
            "available_capital",
            "Available capital",
            o.available_capital().amount(),
            None,
        ),
        metric(
            "required_capital",
            "Required capital",
            o.required_premium_or_margin().amount(),
            None,
        ),
        metric(
            "round_trip_fees",
            "Round-trip fees",
            o.round_trip_fees().amount(),
            None,
        ),
        metric("fee_drag_bps", "Fee drag", o.fee_drag_bps(), Some("bps")),
        metric("max_loss", "Max loss", o.max_loss().amount(), None),
        metric(
            "max_loss_pct",
            "Max loss of capital",
            o.max_loss_pct_of_capital(),
            Some("%"),
        ),
        metric(
            "breakeven_move_pct",
            "Breakeven move",
            o.breakeven_move_pct(),
            Some("%"),
        ),
        metric(
            "iv_1sigma_pct",
            "IV 1-sigma move",
            o.iv_expected_move_1sigma_pct(),
            Some("%"),
        ),
        metric(
            "theta_per_day",
            "Theta per day",
            o.theta_per_day().amount(),
            None,
        ),
    ];
    OptionsSuitabilityViewModel {
        verdict,
        reasons,
        metrics,
    }
}

fn sip(
    c: &tantra_research::CashFlowProjectionSummary,
) -> Result<SipProjectionViewModel, DossierViewError> {
    let mut metrics = vec![metric(
        "total_contributed",
        "Total contributed",
        c.total_contributed().amount(),
        None,
    )];
    if let Some(v) = c.projected_terminal_value() {
        metrics.push(metric(
            "projected_terminal_value",
            "Projected terminal value",
            v.amount(),
            None,
        ));
    }
    if let Some(x) = c.xirr() {
        metrics.push(metric(
            "xirr_pct",
            "XIRR",
            x * Decimal::ONE_HUNDRED,
            Some("%"),
        ));
    }
    if let Some(m) = c.max_drawdown_pct() {
        metrics.push(metric("max_drawdown_pct", "Max drawdown", m, Some("%")));
    }
    let schedule = c.schedule();
    let dates = schedule
        .scheduled_dates()
        .map_err(|e| DossierViewError::Schedule(e.to_string()))?;
    // Basket-lot sizing (gap 0014) has no fixed installment amount; fail closed
    // rather than invent a zero.
    let periodic = schedule
        .periodic_amount()
        .ok_or_else(|| {
            DossierViewError::Schedule(
                "schedule uses basket-lot sizing; no fixed installment amount".to_string(),
            )
        })?
        .amount();
    let initial = schedule.initial_capital().amount();
    // If dates cover exactly the installments, the initial capital rides on the
    // first date; otherwise it is the first (extra) row on its own.
    let merged = dates.len() == usize::from(schedule.installments());
    let mut cumulative = Decimal::ZERO;
    let installments = dates
        .iter()
        .enumerate()
        .map(|(idx, date)| {
            let amount = match (idx, merged) {
                (0, true) => initial + periodic,
                (0, false) => initial,
                _ => periodic,
            };
            cumulative += amount;
            SipInstallmentRow {
                date: date.to_string(),
                amount,
                cumulative,
            }
        })
        .collect();
    let fan = c
        .path()
        .iter()
        .map(|pt| FanPointViewModel {
            date: pt.date_ist.to_string(),
            contributed: pt.contributed.amount(),
            p10: pt.value_p10.map(|m| m.amount()),
            p50: pt.value_p50.map(|m| m.amount()),
            p90: pt.value_p90.map(|m| m.amount()),
        })
        .collect();
    Ok(SipProjectionViewModel {
        metrics,
        installments,
        fan,
    })
}

impl ResearchDossierViewModel {
    /// Projects a dossier into view models.
    pub fn from_dossier(d: &ResearchDossier) -> Result<Self, DossierViewError> {
        let use_case = d.use_case();
        let use_case_label = match use_case {
            UseCaseKind::CapitalDeployment => "Lump-sum deployment",
            UseCaseKind::OptionsSuitability => "Options suitability",
            UseCaseKind::RecurringSavingsPlan => "SIP plan",
            UseCaseKind::CustomResearch => "Custom research",
        }
        .to_string();
        let mut candidates = Vec::with_capacity(d.candidates().len());
        for c in d.candidates() {
            let payoff = match &c.payoff {
                Some(p) => Some(
                    PayoffCurveGeometry::from_spec(p)
                        .map_err(|e| DossierViewError::Payoff(format!("{e:?}")))?,
                ),
                None => None,
            };
            let fees_total = c.estimated_fees.as_ref().map(|f| {
                f.brokerage.amount()
                    + f.stt.amount()
                    + f.exchange_charges.amount()
                    + f.gst.amount()
                    + f.stamp_duty.amount()
                    + f.sebi_charges.amount()
            });
            candidates.push(CandidateRowViewModel {
                symbol: c.plan.instrument.symbol().to_string(),
                exchange: c.plan.instrument.exchange().to_string(),
                side: match c.plan.side {
                    OrderSide::Buy => "BUY",
                    OrderSide::Sell => "SELL",
                }
                .to_string(),
                entry: c.plan.entry.value(),
                stop: c.plan.initial_stop.value(),
                quantity: c.plan.quantity.value(),
                risk_at_stake: c.plan.risk_at_stake.amount(),
                reward_risk: c.plan.reward_risk,
                target_weight: c.target_weight,
                fees_total,
                rationale: c.rationale.clone(),
                payoff,
            });
        }
        let sip = match d.cash_flow() {
            Some(c) => Some(sip(c)?),
            None => None,
        };
        Ok(Self {
            dossier_id: d.dossier_id().to_string(),
            use_case,
            use_case_label,
            question: d.question().to_string(),
            summary: d.summary().to_string(),
            seal: seal(d),
            concentration: d.portfolio_impact().map(concentration),
            options: d.options_check().map(options),
            sip,
            candidates,
        })
    }
}

fn dtext(d: Decimal) -> String {
    d.normalize().to_string()
}

fn metric_line(m: &MetricValue) -> String {
    format!(
        "  {}: {}{}",
        m.label,
        dtext(m.value),
        m.unit.as_deref().unwrap_or("")
    )
}

fn signed(d: Decimal) -> String {
    let n = d.normalize();
    if n.is_sign_negative() {
        n.to_string()
    } else {
        format!("+{n}")
    }
}

fn opt_text(d: Option<Decimal>) -> String {
    d.map_or_else(|| "n/a".to_string(), dtext)
}

/// Render a dossier view model as deterministic plain-text lines (no ANSI).
pub fn dossier_text_lines(vm: &ResearchDossierViewModel) -> Vec<String> {
    let mut out = Vec::new();
    out.push(format!("{} — {}", vm.use_case_label, vm.question));
    out.push(format!("Dossier {}", vm.dossier_id));
    let s = &vm.seal;
    out.push(format!(
        "Seal: {} (actionable: {}) · receipt {} · fees {} · as of {}",
        s.badge.label,
        if s.actionable { "yes" } else { "no" },
        s.receipt_id,
        s.fee_schedule_id,
        s.as_of_ist
    ));
    if !s.unavailable_capabilities.is_empty() {
        out.push(format!(
            "Unavailable: {}",
            s.unavailable_capabilities.join(", ")
        ));
    }
    if !s.backtest_run_ids.is_empty() {
        out.push(format!("Backtests: {}", s.backtest_run_ids.join(", ")));
    }
    out.push(String::new());
    out.push(format!("Summary: {}", vm.summary));
    if let Some(c) = &vm.concentration {
        out.push(format!("Concentration — {}", c.verdict.label));
        out.extend(c.metrics.iter().map(metric_line));
        for b in &c.sector_bars {
            out.push(format!(
                "  Sector {}: {} → {} ({})",
                b.label,
                dtext(b.before),
                dtext(b.after),
                signed(b.delta)
            ));
        }
        out.extend(c.flags.iter().map(|f| format!("  ⚠ {}", f.label)));
    }
    if let Some(o) = &vm.options {
        out.push(format!("Options — {}", o.verdict.label));
        out.extend(o.metrics.iter().map(metric_line));
        out.extend(o.reasons.iter().map(|r| format!("  • {r}")));
    }
    if let Some(sip) = &vm.sip {
        out.push("SIP plan".to_string());
        out.extend(sip.metrics.iter().map(metric_line));
        out.push("  Date        Amount      Cumulative".to_string());
        for r in &sip.installments {
            out.push(format!(
                "  {:<10}  {:<10}  {}",
                r.date,
                dtext(r.amount),
                dtext(r.cumulative)
            ));
        }
    }
    if !vm.candidates.is_empty() {
        out.push("Candidates".to_string());
        for c in &vm.candidates {
            let mut line = format!(
                "  {} {}:{} qty {} @ {} stop {} R:R {}",
                c.side,
                c.exchange,
                c.symbol,
                dtext(c.quantity),
                dtext(c.entry),
                dtext(c.stop),
                dtext(c.reward_risk)
            );
            if let Some(w) = c.target_weight {
                line.push_str(&format!(" weight {}", dtext(w)));
            }
            if let Some(f) = c.fees_total {
                line.push_str(&format!(" fees {}", dtext(f)));
            }
            out.push(line);
            out.push(format!("    {}", c.rationale));
            if let Some(p) = &c.payoff {
                let be: Vec<String> = p.breakevens.iter().map(|d| dtext(*d)).collect();
                out.push(format!(
                    "    Payoff: breakevens [{}] max profit {} max loss {}",
                    be.join(", "),
                    opt_text(p.max_profit),
                    opt_text(p.max_loss)
                ));
            }
        }
    }
    out
}
