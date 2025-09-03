use criterion::{black_box, criterion_group, criterion_main, Criterion};
use zeke_test_utils::{
    builders::*,
    generators::*,
    mocks::{responses, MockEnvironment},
};
use proptest::test_runner::TestRunner;
use proptest::strategy::{Strategy, ValueTree};

fn benchmark_component_builder(c: &mut Criterion) {
    c.bench_function("component_builder", |b| {
        b.iter(|| {
            ComponentBuilder::new()
                .with_name(black_box("benchmark_component"))
                .with_version(black_box(1), black_box(0), black_box(0))
                .build()
        })
    });
}

fn benchmark_requirement_builder(c: &mut Criterion) {
    c.bench_function("requirement_builder", |b| {
        b.iter(|| {
            RequirementBuilder::new()
                .with_id(black_box("REQ-BENCH-001"))
                .with_title(black_box("Benchmark Requirement"))
                .build()
        })
    });
}

fn benchmark_proptest_generation(c: &mut Criterion) {
    let mut group = c.benchmark_group("proptest_generators");
    
    group.bench_function("component_generation", |b| {
        let mut runner = TestRunner::default();
        let strategy = component_strategy();
        
        b.iter(|| {
            let _ = black_box(strategy.new_tree(&mut runner).unwrap().current());
        })
    });
    
    group.bench_function("requirement_generation", |b| {
        let mut runner = TestRunner::default();
        let strategy = requirement_strategy();
        
        b.iter(|| {
            let _ = black_box(strategy.new_tree(&mut runner).unwrap().current());
        })
    });
    
    group.finish();
}

fn benchmark_mock_setup(c: &mut Criterion) {
    c.bench_function("mock_environment_creation", |b| {
        b.iter(|| {
            let _ = black_box(MockEnvironment::new().with_standard_responses());
        })
    });
}

fn benchmark_mock_responses(c: &mut Criterion) {
    let mut group = c.benchmark_group("mock_responses");
    
    group.bench_function("llm_response", |b| {
        b.iter(|| {
            let _ = black_box(responses::successful_code_analysis());
        })
    });
    
    group.bench_function("search_results", |b| {
        b.iter(|| {
            let _ = black_box(responses::semantic_similarity());
        })
    });
    
    group.finish();
}

criterion_group!(
    benches,
    benchmark_component_builder,
    benchmark_requirement_builder,
    benchmark_proptest_generation,
    benchmark_mock_setup,
    benchmark_mock_responses
);

criterion_main!(benches);