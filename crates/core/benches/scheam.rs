use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use idsync_core::Attribute;
use scim_v2::models::scim_schema::get_schemas;

fn deserialize_scim_attributes(c: &mut Criterion) {
    let jsons: Vec<String> = get_schemas(vec!["user", "enterprise_user", "group"])
        .unwrap()
        .into_iter()
        .flat_map(|schema| schema.attributes)
        .map(|attribute| serde_json::to_string(&attribute).unwrap())
        .collect();

    c.bench_function("deserialize_scim_attributes", |b| {
        b.iter(|| {
            for json in &jsons {
                black_box(serde_json::from_str::<Attribute>(black_box(json)).unwrap());
            }
        })
    });
}

criterion_group!(benches, deserialize_scim_attributes);
criterion_main!(benches);