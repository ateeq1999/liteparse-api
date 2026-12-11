use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("batches", |table| {
            table.id();
            table.string("status").index();
            table.integer("total").default(0);
            table.integer("completed").default(0);
            table.integer("failed").default(0);
            table.json("options");
            table.timestamps();
        })
        .await
}
