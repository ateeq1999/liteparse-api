use laravel::config::Section;
use laravel::queue::{Queueable, job};

use crate::actions;
use crate::config::liteparse_api::LiteparseApi;

#[derive(Queueable)]
pub struct RunParse {
    pub run_id: i64,
}

#[job]
impl RunParse {
    async fn handle(self, settings: Section<LiteparseApi>) -> laravel::Result<()> {
        actions::parse_document::execute(self.run_id, &settings).await?;

        Ok(())
    }
}
