use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("documents", |table| {
            table.id();
            table.string("name");
            table.string("path");
            table.string("extension").length(16);
            table.string("mime_type").nullable();
            table.big_integer("size_bytes");
            table.string("checksum").length(64).unique();
            table.integer("page_count").nullable();
            table.big_integer("character_count").nullable();
            table.timestamp("last_parsed_at").nullable();
            table.timestamps();

            table.index(["extension", "created_at"]);
        })
        .await
}
