//! Decisions for a single order. Core must read and apply each decision under
//! the same order lock and transaction used by production and `OrderConfirmed`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderState<'a> {
    PendingPayment,
    Confirmed,
    Completed,
    Cancelled(Option<Cancellation<'a>>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobState {
    WaitingForApproval,
    RevisionRequired,
    Approved,
    InProduction,
    QualityCheck,
    Completed,
    Cancelled,
}

#[derive(Clone, Copy, Debug)]
pub struct ProductionJob<'a> {
    pub state: JobState,
    pub start: JobStart<'a>,
}

impl ProductionJob<'_> {
    fn has_started(self) -> bool {
        !matches!(self.start, JobStart::NotStarted)
            || matches!(
                self.state,
                JobState::InProduction | JobState::QualityCheck | JobState::Completed
            )
    }
}

#[derive(Clone, Copy, Debug)]
pub enum JobStart<'a> {
    NotStarted,
    Historical(Option<i64>),
    Recorded(StartReceipt<'a>),
}

#[derive(Clone, Copy, Debug)]
pub struct StartTarget<'a> {
    pub job: ProductionJob<'a>,
    pub item_cancelled: bool,
    pub batch_available: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartReceipt<'a> {
    pub operation_id: &'a str,
    pub job_started_at_ms: i64,
    pub first_production_at_ms: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartDecision<'a> {
    Apply(StartReceipt<'a>),
    Replay {
        receipt: StartReceipt<'a>,
        /// A resume still depends on the durable local print attempt.
        print_eligible: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RefundAmounts {
    pub items_minor: i64,
    pub shipping_minor: i64,
}

/// The verified transaction that paid for this order, with all allocations
/// against that transaction (including refunds that are still pending).
pub struct OriginalPayment<'a> {
    pub id: &'a str,
    pub currency: &'a str,
    pub total_minor: i64,
    pub shipping_minor: i64,
    pub allocated: RefundAmounts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cancellation<'a> {
    pub original_payment_id: &'a str,
    pub currency: &'a str,
    pub refund: Option<RefundAmounts>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CancellationDecision<'a> {
    /// Cancel the order and its jobs, release capacity and shipping allocations,
    /// revoke batches, and record the refund obligation in the same transaction.
    Apply(Cancellation<'a>),
    Replay(Cancellation<'a>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CancellationRejection {
    ProductionStarted,
    OrderClosed,
    NoVerifiedPayment,
    InvalidRefundBalance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartRejection {
    ClientRequiresUpgrade,
    MissingOperationId,
    JobUnavailable,
    JobAlreadyStarted,
    JobNotApproved,
    MissingProductionCutoff,
}

#[derive(Clone, Copy, Debug)]
pub struct Order<'a> {
    pub state: OrderState<'a>,
    /// The first committed start, retained through all later job status changes.
    pub first_production_at_ms: Option<i64>,
}

impl<'a> Order<'a> {
    pub fn cancel(
        self,
        jobs: &[ProductionJob<'_>],
        payment: Option<&OriginalPayment<'a>>,
    ) -> Result<CancellationDecision<'a>, CancellationRejection> {
        match self.state {
            OrderState::Cancelled(Some(cancellation)) => {
                return Ok(CancellationDecision::Replay(cancellation));
            }
            OrderState::Cancelled(None) | OrderState::Completed => {
                return Err(CancellationRejection::OrderClosed);
            }
            OrderState::PendingPayment | OrderState::Confirmed => {}
        }
        if self.first_production_at_ms.is_some() || jobs.iter().any(|job| job.has_started()) {
            return Err(CancellationRejection::ProductionStarted);
        }

        let payment = payment.ok_or(CancellationRejection::NoVerifiedPayment)?;
        if payment.id.trim().is_empty()
            || payment.currency.trim().is_empty()
            || payment.shipping_minor < 0
            || payment.total_minor < payment.shipping_minor
        {
            return Err(CancellationRejection::InvalidRefundBalance);
        }
        let items_minor = payment.total_minor - payment.shipping_minor;
        if !(0..=items_minor).contains(&payment.allocated.items_minor)
            || !(0..=payment.shipping_minor).contains(&payment.allocated.shipping_minor)
        {
            return Err(CancellationRejection::InvalidRefundBalance);
        }
        let remaining = RefundAmounts {
            items_minor: items_minor - payment.allocated.items_minor,
            shipping_minor: payment.shipping_minor - payment.allocated.shipping_minor,
        };

        Ok(CancellationDecision::Apply(Cancellation {
            original_payment_id: payment.id,
            currency: payment.currency,
            refund: (remaining.items_minor != 0 || remaining.shipping_minor != 0)
                .then_some(remaining),
        }))
    }

    pub fn can_prepare_item(self, item_cancelled: bool) -> bool {
        self.state == OrderState::Confirmed && !item_cancelled
    }

    /// Read the job, item and batch from Core after checking authorization and
    /// operation scope. Persist the receipt and cutoff with `InProduction` and
    /// return them only after commit. A replay refers to the original start.
    /// Studio must recover the same local print attempt by operation ID.
    /// When the order cutoff is absent, `jobs` must include its complete start
    /// history, including jobs which are no longer active.
    pub fn start_print(
        self,
        supports_core_start: bool,
        target: StartTarget<'a>,
        jobs: &[ProductionJob<'_>],
        operation_id: &'a str,
        now_ms: i64,
    ) -> Result<StartDecision<'a>, StartRejection> {
        if !supports_core_start {
            return Err(StartRejection::ClientRequiresUpgrade);
        }
        if operation_id.trim().is_empty() {
            return Err(StartRejection::MissingOperationId);
        }
        let job = target.job;
        let available = self.can_prepare_item(target.item_cancelled) && target.batch_available;
        if let JobStart::Recorded(receipt) = job.start
            && receipt.operation_id == operation_id
        {
            return Ok(StartDecision::Replay {
                receipt,
                print_eligible: available && job.state == JobState::InProduction,
            });
        }
        if !available || job.state == JobState::Cancelled {
            return Err(StartRejection::JobUnavailable);
        }
        if job.has_started() {
            return Err(StartRejection::JobAlreadyStarted);
        }
        match job.state {
            JobState::Approved => Ok(StartDecision::Apply(StartReceipt {
                operation_id,
                job_started_at_ms: now_ms,
                first_production_at_ms: self.cutoff_for_start(jobs, now_ms)?,
            })),
            _ => Err(StartRejection::JobNotApproved),
        }
    }

    fn cutoff_for_start(
        self,
        jobs: &[ProductionJob<'_>],
        now_ms: i64,
    ) -> Result<i64, StartRejection> {
        if let Some(cutoff) = self.first_production_at_ms {
            return Ok(cutoff);
        }

        let mut first: Option<i64> = None;
        for job in jobs.iter().filter(|job| job.has_started()) {
            let started = match job.start {
                JobStart::Historical(Some(started)) => started,
                JobStart::Recorded(receipt) => receipt.first_production_at_ms,
                JobStart::Historical(None) | JobStart::NotStarted => {
                    return Err(StartRejection::MissingProductionCutoff);
                }
            };
            first = Some(first.map_or(started, |earlier| earlier.min(started)));
        }
        Ok(first.unwrap_or(now_ms))
    }
}

#[cfg(test)]
#[path = "order_cancellation/tests.rs"]
mod tests;
