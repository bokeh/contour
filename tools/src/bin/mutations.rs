//! Compile isolated copies with a single plausible fault. A compiler error,
//! process crash or timeout must never count as a detected mutation.
use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const CHANGES: &[(&str, &str, &str, &str)] = &[
    (
        "ignore the face mask",
        "input.mask[i] == 0",
        "true",
        "explicit_mask_drops_only_the_named_face",
    ),
    (
        "drop partial quads",
        "if size >= 3",
        "if size >= 4",
        "one_missing_corner_preserves_the_other_three",
    ),
    (
        "omit exposed diagonals on rectilinear grids",
        "if diagonal || exposed[a]",
        "if exposed[a]",
        "rectilinear_grid_matches_expanded_coordinates_for_every_mask",
    ),
    (
        "reverse the saddle tie",
        "> 0.;",
        ">= 0.;",
        "saddle_connectivity_follows",
    ),
    (
        "ignore threshold equality",
        "|h| h < z",
        "|h| h <= z",
        "a_constant_plateau_belongs",
    ),
    (
        "lose a tiny interpolation weight",
        "let wb = (h * scale - za) / (zb - za);",
        "let wb = 1. - wa;",
        "tiny_nonzero_weight",
    ),
    (
        "round weighted coordinates separately near a vertex",
        "if !delta.is_finite() {",
        "if !delta.is_finite() || wa.max(wb) > 0.99 {",
        "rounding_near_a_vertex",
    ),
    (
        "leave old edge crossings",
        "self.hits.fill(0);",
        "",
        "changing_level_count_and_values",
    ),
    (
        "carry generated points into the next frame",
        "self.points.crossings.clear();",
        "",
        "each_frame_reuses_the_crossing_buffer",
    ),
    (
        "skip invalidation on NaN",
        ".all(|(&ok, v)| ok == v.is_finite())",
        ".all(|_| true)",
        "mask_changes_in_place",
    ),
    (
        "reverse upper edge winding",
        "|&(a, b)| (b, a)",
        "|&(a, b)| (a, b)",
        "both_ends_of_a_boundary_edge",
    ),
    (
        "attach holes to largest shell",
        "a.area.total_cmp(&b.area)",
        "b.area.total_cmp(&a.area)",
        "hole_in_a_nested_island",
    ),
    (
        "skip indexed rays at a shared vertex height",
        "p[1] < b[1]",
        "p[1] <= b[1]",
        "concave_shell_rejects_hole_in_its_bounding_box_notch",
    ),
    (
        "keep assigned probes in later shell searches",
        "next[i] = next[i + 1];",
        "",
        "later_shells_skip_assigned_holes_at_the_same_height",
    ),
    (
        "retain last face mask",
        "v.mask.fill(0);",
        "",
        "exported_entry_points_can_recover",
    ),
    (
        "mistake a rounding-scale sliver for a hole",
        "area.abs() <= uncertainty",
        "area.abs() <= 0. * uncertainty",
        "independently_rounded_crossings",
    ),
    (
        "leave stale incoming links",
        "self.prev[b as usize] = NONE;",
        "",
        "trace_clears_links_before_reporting",
    ),
    (
        "mix output layers",
        "layers != Layers::Lines",
        "layers != Layers::Fills",
        "switching_layers_does_not_leak",
    ),
    (
        "exempt closing vertices from the output limit",
        "remaining.take_vertices(ring.len())?",
        "remaining.take_vertices(ring.len() - 1)?",
        "output_limit_is_shared_by_both_layers",
    ),
    (
        "charge only the first level of a cell",
        "remaining.take_edges(high - low)?",
        "remaining.take_edges(1)?",
        "over_budget_cell_stops_before_caching_intersections",
    ),
];

fn check_anchor(description: &str, before: &str, sources: impl Iterator<Item = impl AsRef<str>>) {
    let matches: usize = sources.map(|s| s.as_ref().matches(before).count()).sum();
    assert_eq!(matches, 1, "{description}");
}

fn source_files(root: &Path) -> impl Iterator<Item = (std::ffi::OsString, String)> + '_ {
    fs::read_dir(root).unwrap().filter_map(|entry| {
        let entry = entry.unwrap();
        let path = entry.path();
        (path.is_file() && path.extension().is_some_and(|ext| ext == "rs"))
            .then(|| (entry.file_name(), fs::read_to_string(path).unwrap()))
    })
}

fn main() {
    let scratch = std::path::Path::new("target/mutations/src");
    fs::create_dir_all(scratch).unwrap();
    fs::create_dir_all(scratch.join("../docs")).unwrap();
    fs::copy("rust/docs/API.md", scratch.join("../docs/API.md")).unwrap();
    // Only the top-level modules are mutation targets. Copy each module's
    // tests unchanged so that a fault cannot also alter the expected result.
    for entry in fs::read_dir("rust/src").unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            let dest = scratch.join(entry.file_name());
            fs::create_dir_all(&dest).unwrap();
            for test in fs::read_dir(path).unwrap() {
                let test = test.unwrap();
                if test.path().extension().is_some_and(|ext| ext == "rs") {
                    fs::copy(test.path(), dest.join(test.file_name())).unwrap();
                }
            }
        }
    }
    let files: Vec<_> = source_files(Path::new("rust/src")).collect();
    for &(description, before, after, test) in CHANGES {
        check_anchor(description, before, files.iter().map(|(_, source)| source));
        for (file, s) in &files {
            fs::write(scratch.join(file), s.replace(before, after)).unwrap();
        }
        let compiled = Command::new("rustc")
            .current_dir(scratch)
            .args([
                "--edition=2021",
                "--test",
                "-A",
                "unused_variables",
                "lib.rs",
                "-o",
                "changed",
            ])
            .status()
            .unwrap();
        assert!(compiled.success(), "{description}");
        let start = Instant::now();
        let mut child = Command::new(scratch.join("changed"))
            .arg(test)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        while child.try_wait().unwrap().is_none() {
            if start.elapsed() > Duration::from_secs(10) {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("timeout for {description}");
            }
            thread::sleep(Duration::from_millis(10));
        }
        let result = child.wait_with_output().unwrap();
        let stdout = String::from_utf8_lossy(&result.stdout);
        assert!(
            result.status.code() == Some(101)
                && stdout.contains("1 failed")
                && stdout.contains("test result: FAILED"),
            "{description} {stdout}"
        );
        println!("Detected {description}");
    }
    println!("Detected all {} deliberate changes", CHANGES.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mutation_anchor_matches_once() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rust/src");
        let files: Vec<_> = source_files(&root).collect();
        for &(description, before, _, _) in CHANGES {
            check_anchor(description, before, files.iter().map(|(_, source)| source));
        }
    }

    #[test]
    fn every_mutation_filter_names_a_test() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rust/src");
        let mut tests = String::new();
        for entry in fs::read_dir(root).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                for (_, source) in source_files(&path) {
                    tests.push_str(&source);
                }
            }
        }
        // Kernel tests use ordinary #[test] functions in each module's directory.
        let names: Vec<_> = tests
            .split("#[test]")
            .skip(1)
            .filter_map(|block| block.split_once("fn ")?.1.split_once('(').map(|p| p.0))
            .collect();
        for &(_, _, _, filter) in CHANGES {
            assert!(names.iter().any(|name| name.contains(filter)), "{filter}");
        }
    }
}
