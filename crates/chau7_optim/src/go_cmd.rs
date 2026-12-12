use crate::tracking;
use crate::utils::truncate;
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::ffi::OsString;
use std::process::Command;

#[derive(Debug, Deserialize)]
struct GoTestEvent {
    #[serde(rename = "ImportPath")]
    import_path: Option<String>,
    #[serde(rename = "Action")]
    action: String,
    #[serde(rename = "Package")]
    package: Option<String>,
    #[serde(rename = "Test")]
    test: Option<String>,
    #[serde(rename = "Output")]
    output: Option<String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
enum PackageFailure {
    #[default]
    None,
    Package,
    Build,
}

#[derive(Debug, Default)]
struct PackageResult {
    pass: usize,
    skip: usize,
    failure: PackageFailure,
    diagnostics: Vec<String>,
    active_output: HashMap<String, Vec<String>>,
    failed_tests: Vec<(String, Vec<String>)>, // (test_name, output_lines)
}

pub fn run_test(args: &[String], verbose: u8) -> Result<()> {
    let timer = tracking::TimedExecution::start();

    let mut cmd = Command::new("go");
    cmd.arg("test");

    // Force JSON output if not already specified
    if !args.iter().any(|a| a == "-json") {
        cmd.arg("-json");
    }

    for arg in args {
        cmd.arg(arg);
    }

    if verbose > 0 {
        eprintln!("Running: go test -json {}", args.join(" "));
    }

    let output = cmd
        .output()
        .context("Failed to run go test. Is Go installed?")?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let raw = format!("{}\n{}", stdout, stderr);

    let exit_code = output
        .status
        .code()
        .unwrap_or(if output.status.success() { 0 } else { 1 });
    let filtered = filter_go_test_json(&stdout);

    if let Some(hint) = crate::tee::tee_and_hint(&raw, "go_test", exit_code) {
        println!("{}\n{}", filtered, hint);
    } else {
        println!("{}", filtered);
    }

    // Include stderr if present (build errors, etc.)
    if !stderr.trim().is_empty() {
        eprintln!("{}", stderr.trim());
    }

    timer.track(
        &format!("go test {}", args.join(" ")),
        &format!("rtk go test {}", args.join(" ")),
        &raw,
        &filtered,
    );

    // Preserve exit code for CI/CD
    if !output.status.success() {
        std::process::exit(exit_code);
    }

    Ok(())
}

pub fn run_build(args: &[String], verbose: u8) -> Result<()> {
    let timer = tracking::TimedExecution::start();

    let mut cmd = Command::new("go");
    cmd.arg("build");

    for arg in args {
        cmd.arg(arg);
    }

    if verbose > 0 {
        eprintln!("Running: go build {}", args.join(" "));
    }

    let output = cmd
        .output()
        .context("Failed to run go build. Is Go installed?")?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let raw = format!("{}\n{}", stdout, stderr);

    let exit_code = output
        .status
        .code()
        .unwrap_or(if output.status.success() { 0 } else { 1 });
    let filtered = filter_go_build(&raw);

    if let Some(hint) = crate::tee::tee_and_hint(&raw, "go_build", exit_code) {
        if !filtered.is_empty() {
            println!("{}\n{}", filtered, hint);
        } else {
            println!("{}", hint);
        }
    } else if !filtered.is_empty() {
        println!("{}", filtered);
    }

    timer.track(
        &format!("go build {}", args.join(" ")),
        &format!("rtk go build {}", args.join(" ")),
        &raw,
        &filtered,
    );

    // Preserve exit code for CI/CD
    if !output.status.success() {
        std::process::exit(exit_code);
    }

    Ok(())
}

pub fn run_vet(args: &[String], verbose: u8) -> Result<()> {
    let timer = tracking::TimedExecution::start();

    let mut cmd = Command::new("go");
    cmd.arg("vet");

    for arg in args {
        cmd.arg(arg);
    }

    if verbose > 0 {
        eprintln!("Running: go vet {}", args.join(" "));
    }

    let output = cmd
        .output()
        .context("Failed to run go vet. Is Go installed?")?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let raw = format!("{}\n{}", stdout, stderr);

    let exit_code = output
        .status
        .code()
        .unwrap_or(if output.status.success() { 0 } else { 1 });
    let filtered = filter_go_vet(&raw);

    if let Some(hint) = crate::tee::tee_and_hint(&raw, "go_vet", exit_code) {
        if !filtered.is_empty() {
            println!("{}\n{}", filtered, hint);
        } else {
            println!("{}", hint);
        }
    } else if !filtered.is_empty() {
        println!("{}", filtered);
    }

    timer.track(
        &format!("go vet {}", args.join(" ")),
        &format!("rtk go vet {}", args.join(" ")),
        &raw,
        &filtered,
    );

    // Preserve exit code for CI/CD
    if !output.status.success() {
        std::process::exit(exit_code);
    }

    Ok(())
}

pub fn run_other(args: &[OsString], verbose: u8) -> Result<()> {
    if args.is_empty() {
        anyhow::bail!("go: no subcommand specified");
    }

    let timer = tracking::TimedExecution::start();

    let subcommand = args[0].to_string_lossy();
    let mut cmd = Command::new("go");
    cmd.arg(&*subcommand);

    for arg in &args[1..] {
        cmd.arg(arg);
    }

    if verbose > 0 {
        eprintln!("Running: go {} ...", subcommand);
    }

    let output = cmd
        .output()
        .with_context(|| format!("Failed to run go {}", subcommand))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let raw = format!("{}\n{}", stdout, stderr);

    print!("{}", stdout);
    eprint!("{}", stderr);

    timer.track(
        &format!("go {}", subcommand),
        &format!("rtk go {}", subcommand),
        &raw,
        &raw, // No filtering for unsupported commands
    );

    // Preserve exit code
    if !output.status.success() {
        std::process::exit(output.status.code().unwrap_or(1));
    }

    Ok(())
}

impl PackageResult {
    // Go emits a package failure after its individual test failures. Count
    // that once only when there were no named failures (e.g. TestMain).
    fn failure_count(&self) -> usize {
        self.failed_tests
            .len()
            .max(usize::from(self.failure != PackageFailure::None))
    }

    fn record(&mut self, event: GoTestEvent) {
        match (event.action.as_str(), event.test) {
            ("pass" | "skip", Some(test)) => {
                self.active_output.remove(&test);
                if event.action == "pass" {
                    self.pass += 1;
                } else {
                    self.skip += 1;
                }
            }
            ("fail", Some(test)) => {
                let output = self.active_output.remove(&test).unwrap_or_default();
                self.failed_tests.push((test, output));
            }
            ("fail", None) if self.failure != PackageFailure::Build => {
                self.failure = PackageFailure::Package;
            }
            ("build-fail", _) => self.failure = PackageFailure::Build,
            ("output" | "build-output", test) => {
                let Some(output) = event.output else { return };
                let line = output.trim_end();
                if line.is_empty() || line.starts_with("=== RUN") || line.starts_with("--- FAIL") {
                    return;
                }
                if let Some(test) = test {
                    let lines = self.active_output.entry(test).or_default();
                    if lines.len() < 5 && relevant_failure_line(line) {
                        lines.push(truncate(line, 100));
                    }
                } else if self.diagnostics.len() < 10 {
                    self.diagnostics.push(truncate(line, 120));
                }
            }
            _ => {}
        }
    }
}

fn relevant_failure_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    ["error", "expected", "got", "panic"]
        .iter()
        .any(|key| lower.contains(key))
        || line.trim().starts_with("at ")
}

/// Parse go test -json output (NDJSON format)
fn filter_go_test_json(output: &str) -> String {
    let mut packages: HashMap<String, PackageResult> = HashMap::new();
    for line in output.lines() {
        let Ok(mut event) = serde_json::from_str::<GoTestEvent>(line) else {
            continue;
        };
        let package = event
            .package
            .take()
            .or_else(|| event.import_path.take())
            .unwrap_or_else(|| "unknown".to_string());
        packages.entry(package).or_default().record(event);
    }

    // Build summary
    let total_packages = packages.len();
    let total_pass: usize = packages.values().map(|p| p.pass).sum();
    let total_fail: usize = packages.values().map(PackageResult::failure_count).sum();
    let total_skip: usize = packages.values().map(|p| p.skip).sum();

    if total_fail == 0 && total_pass == 0 {
        return "Go test: No tests found".to_string();
    }

    if total_fail == 0 {
        return format!(
            "✓ Go test: {} passed in {} packages",
            total_pass, total_packages
        );
    }

    let mut result = String::new();
    result.push_str(&format!(
        "Go test: {} passed, {} failed",
        total_pass, total_fail
    ));
    if total_skip > 0 {
        result.push_str(&format!(", {} skipped", total_skip));
    }
    result.push_str(&format!(" in {} packages\n", total_packages));
    result.push_str("═══════════════════════════════════════\n");

    // Show failed tests grouped by package
    for (package, pkg_result) in packages.iter() {
        if pkg_result.failure_count() == 0 {
            continue;
        }

        if pkg_result.failure == PackageFailure::Build {
            result.push_str(&format!(
                "\n📦 {} (BUILD FAILED)\n",
                compact_package_name(package),
            ));
            for err in &pkg_result.diagnostics {
                result.push_str(&format!("     {err}\n"));
            }
            continue;
        }

        result.push_str(&format!(
            "\n📦 {} ({} passed, {} failed)\n",
            compact_package_name(package),
            pkg_result.pass,
            pkg_result.failure_count()
        ));
        if pkg_result.failed_tests.is_empty() {
            for line in &pkg_result.diagnostics {
                result.push_str(&format!("     {line}\n"));
            }
        }

        for (test, outputs) in &pkg_result.failed_tests {
            result.push_str(&format!("  ❌ {}\n", test));

            for line in outputs {
                result.push_str(&format!("     {line}\n"));
            }
        }
    }

    result.trim().to_string()
}

/// Filter go build output - show only errors
fn filter_go_build(output: &str) -> String {
    let mut errors: Vec<String> = Vec::new();

    for line in output.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_lowercase();

        // Skip package markers (# package/name lines without errors)
        if trimmed.starts_with('#') && !lower.contains("error") {
            continue;
        }

        // Collect error lines (file:line:col format or error keywords)
        if !trimmed.is_empty()
            && (lower.contains("error")
                || trimmed.contains(".go:")
                || lower.contains("undefined")
                || lower.contains("cannot"))
        {
            errors.push(trimmed.to_string());
        }
    }

    if errors.is_empty() {
        return "✓ Go build: Success".to_string();
    }

    let mut result = String::new();
    result.push_str(&format!("Go build: {} errors\n", errors.len()));
    result.push_str("═══════════════════════════════════════\n");

    for (i, error) in errors.iter().take(20).enumerate() {
        result.push_str(&format!("{}. {}\n", i + 1, truncate(error, 120)));
    }

    if errors.len() > 20 {
        result.push_str(&format!("\n... +{} more errors\n", errors.len() - 20));
    }

    result.trim().to_string()
}

/// Filter go vet output - show issues
fn filter_go_vet(output: &str) -> String {
    let mut issues: Vec<String> = Vec::new();

    for line in output.lines() {
        let trimmed = line.trim();

        // Collect issue lines (vet reports issues with file:line:col format)
        if !trimmed.is_empty() && !trimmed.starts_with('#') && trimmed.contains(".go:") {
            issues.push(trimmed.to_string());
        }
    }

    if issues.is_empty() {
        return "✓ Go vet: No issues found".to_string();
    }

    let mut result = String::new();
    result.push_str(&format!("Go vet: {} issues\n", issues.len()));
    result.push_str("═══════════════════════════════════════\n");

    for (i, issue) in issues.iter().take(20).enumerate() {
        result.push_str(&format!("{}. {}\n", i + 1, truncate(issue, 120)));
    }

    if issues.len() > 20 {
        result.push_str(&format!("\n... +{} more issues\n", issues.len() - 20));
    }

    result.trim().to_string()
}

/// Compact package name (remove long paths)
fn compact_package_name(package: &str) -> String {
    // Remove common module prefixes like github.com/user/repo/
    if let Some(pos) = package.rfind('/') {
        package[pos + 1..].to_string()
    } else {
        package.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_failure_cannot_be_reported_as_success() {
        let result = filter_go_test_json(
            r#"{"Action":"pass","Test":"Good","Package":"example"}
{"Action":"output","Output":"TestMain returned 1","Package":"example"}
{"Action":"fail","Package":"example"}"#,
        );
        assert!(result.contains("1 passed, 1 failed"));
        assert!(result.contains("TestMain returned 1"));

        let build = filter_go_test_json(
            r#"{"Action":"build-output","ImportPath":"example","Output":"undefined: invalid"}
{"Action":"build-fail","ImportPath":"example"}
{"Action":"fail","Package":"example"}"#,
        );
        assert!(build.contains("1 failed in 1 packages"));
        assert!(build.contains("undefined: invalid"));
    }

    #[test]
    fn passing_and_skipped_tests_release_output_and_failed_tests_keep_five_lines() {
        let mut package = PackageResult::default();
        for action in ["pass", "skip", "fail"] {
            for _ in 0..100 {
                package.record(
                    serde_json::from_str(
                        r#"{"Action":"output","Test":"T","Output":"error detail"}"#,
                    )
                    .unwrap(),
                );
            }
            assert_eq!(package.active_output["T"].len(), 5);
            package.record(
                serde_json::from_value(serde_json::json!({"Action":action,"Test":"T"})).unwrap(),
            );
            assert!(package.active_output.is_empty());
        }
        assert_eq!(package.failure_count(), 1);
        assert_eq!(package.failed_tests[0].1.len(), 5);
    }

    #[test]
    fn test_filter_go_test_all_pass() {
        let output = r#"{"Time":"2024-01-01T10:00:00Z","Action":"run","Package":"example.com/foo","Test":"TestBar"}
{"Time":"2024-01-01T10:00:01Z","Action":"output","Package":"example.com/foo","Test":"TestBar","Output":"=== RUN   TestBar\n"}
{"Time":"2024-01-01T10:00:02Z","Action":"pass","Package":"example.com/foo","Test":"TestBar","Elapsed":0.5}
{"Time":"2024-01-01T10:00:02Z","Action":"pass","Package":"example.com/foo","Elapsed":0.5}"#;

        let result = filter_go_test_json(output);
        assert!(result.contains("✓ Go test"));
        assert!(result.contains("1 passed"));
        assert!(result.contains("1 packages"));
    }

    #[test]
    fn test_filter_go_test_with_failures() {
        let output = r#"{"Time":"2024-01-01T10:00:00Z","Action":"run","Package":"example.com/foo","Test":"TestFail"}
{"Time":"2024-01-01T10:00:01Z","Action":"output","Package":"example.com/foo","Test":"TestFail","Output":"=== RUN   TestFail\n"}
{"Time":"2024-01-01T10:00:02Z","Action":"output","Package":"example.com/foo","Test":"TestFail","Output":"    Error: expected 5, got 3\n"}
{"Time":"2024-01-01T10:00:03Z","Action":"fail","Package":"example.com/foo","Test":"TestFail","Elapsed":0.5}
{"Time":"2024-01-01T10:00:03Z","Action":"fail","Package":"example.com/foo","Elapsed":0.5}"#;

        let result = filter_go_test_json(output);
        assert!(result.contains("1 failed"));
        assert!(result.contains("TestFail"));
        assert!(result.contains("expected 5, got 3"));
    }

    #[test]
    fn test_filter_go_build_success() {
        let output = "";
        let result = filter_go_build(output);
        assert!(result.contains("✓ Go build"));
        assert!(result.contains("Success"));
    }

    #[test]
    fn test_filter_go_build_errors() {
        let output = r#"# example.com/foo
main.go:10:5: undefined: missingFunc
main.go:15:2: cannot use x (type int) as type string"#;

        let result = filter_go_build(output);
        assert!(result.contains("2 errors"));
        assert!(result.contains("undefined: missingFunc"));
        assert!(result.contains("cannot use x"));
    }

    #[test]
    fn test_filter_go_vet_no_issues() {
        let output = "";
        let result = filter_go_vet(output);
        assert!(result.contains("✓ Go vet"));
        assert!(result.contains("No issues found"));
    }

    #[test]
    fn test_filter_go_vet_with_issues() {
        let output = r#"main.go:42:2: Printf format %d has arg x of wrong type string
utils.go:15:5: unreachable code"#;

        let result = filter_go_vet(output);
        assert!(result.contains("2 issues"));
        assert!(result.contains("Printf format"));
        assert!(result.contains("unreachable code"));
    }

    #[test]
    fn test_filter_go_test_build_failure() {
        let output = r#"{"Action":"build-output","Package":"example.com/foo","Output":"main.go:5:2: undefined: bar\n"}
{"Action":"build-fail","Package":"example.com/foo"}"#;

        let result = filter_go_test_json(output);
        assert!(result.contains("BUILD FAILED"));
        assert!(result.contains("undefined: bar"));
    }

    #[test]
    fn test_compact_package_name() {
        assert_eq!(compact_package_name("github.com/user/repo/pkg"), "pkg");
        assert_eq!(compact_package_name("example.com/foo"), "foo");
        assert_eq!(compact_package_name("simple"), "simple");
    }
}
