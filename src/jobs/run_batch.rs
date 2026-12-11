use laravel::config::Section;
use laravel::model::update;
use laravel::queue::{Queueable, job};

use crate::actions;
use crate::config::liteparse_api::LiteparseApi;
use crate::models::{Batch, BatchStatus, ParseRun, RunStatus};

#[derive(Queueable)]
pub struct RunBatch {
    pub batch_id: i64,
}

#[job]
impl RunBatch {
    async fn handle(self, settings: Section<LiteparseApi>) -> laravel::Result<()> {
        let mut batch = Batch::find_or_fail(self.batch_id).await?;

        update!(batch {
            status: BatchStatus::Running
        })
        .await?;

        let runs = ParseRun::query()
            .filter(ParseRun::batch_id.eq(batch.id))
            .order_by(ParseRun::id)
            .get()
            .await?;

        let mut completed = 0_i32;
        let mut failed = 0_i32;

        for run in runs {
            match run.status {
                RunStatus::Completed => completed += 1,
                RunStatus::Failed => failed += 1,
                RunStatus::Queued | RunStatus::Running => {
                    let run = actions::parse_document::execute(run.id, &settings).await?;
                    match run.status {
                        RunStatus::Completed => completed += 1,
                        RunStatus::Failed => failed += 1,
                        RunStatus::Queued | RunStatus::Running => {}
                    }
                }
            }
        }

        let status = if failed == 0 {
            BatchStatus::Completed
        } else if completed == 0 {
            BatchStatus::Failed
        } else {
            BatchStatus::Partial
        };

        update!(batch {
            status,
            completed,
            failed,
        })
        .await?;

        Ok(())
    }
}
