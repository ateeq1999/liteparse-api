use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("parse_runs", |table| {
            table.id();
            table.foreign_id("document_id").constrained().cascade_on_delete();
            table
                .foreign_id("batch_id")
                .nullable()
                .references("batches")
                .null_on_delete();
            table.string("status").index();
            table.string("format");
            table.string("target_pages").nullable();
            table.boolean("ocr_enabled").default(false);
            table.integer("total_pages").nullable();
            table.integer("page_count").nullable();
            table.big_integer("character_count").nullable();
            table.big_integer("duration_ms").nullable();
            table.string("output_path").nullable();
            table.text("error").nullable();
            table.json("options");
            table.timestamp("started_at").nullable();
            table.timestamp("completed_at").nullable();
            table.timestamps();

            table.index(["document_id", "created_at"]);
            table.index(["batch_id", "status"]);
        })
        .await
}
