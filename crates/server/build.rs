fn main() {
    // SQL 파일을 더하기만 해도 다시 컴파일해서 실행 파일에 넣는다.
    println!("cargo::rerun-if-changed=migrations");

    // 진짜 PostgreSQL이 필요한 테스트는 주소가 있을 때만 돌린다.
    println!("cargo::rerun-if-env-changed=TEST_DATABASE_URL");
    println!("cargo::rustc-check-cfg=cfg(test_database)");
    if std::env::var_os("TEST_DATABASE_URL").is_some_and(|url| !url.is_empty()) {
        println!("cargo::rustc-cfg=test_database");
    }
}
