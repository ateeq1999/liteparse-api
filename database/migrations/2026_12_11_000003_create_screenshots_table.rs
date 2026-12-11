use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("screenshots", |table| {
            table.id();
            table.foreign_id("document_id").constrained().cascade_on_delete();
            table.integer("page_number");
            table.integer("width");
            table.integer("height");
            table.string("path");
            table.big_integer("size_bytes");
            table.timestamps();

            table.unique(["document_id", "page_number"]);
        })
        .await
}
