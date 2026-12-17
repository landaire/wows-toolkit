load("@prelude//rust:cargo_buildscript.bzl", "buildscript_run")

# Every crate but wgcheck is on the workspace edition; a crate that pins its own
# has to say so here too, because the Rust rules cannot read Cargo.toml.
# scripts/test-workspace-package-metadata.nu fails when the two disagree.
_DEFAULT_EDITION = "2024"

def _cargo_env(crate, package, version):
    # A pre-release suffix belongs to _PRE, not to _PATCH, which is what a
    # plain split on "." would produce for 1.0.2-beta1.
    core, _, pre = version.partition("-")
    version_parts = core.split(".")
    return {
        "CARGO_CRATE_NAME": crate,
        "CARGO_MANIFEST_DIR": ".",
        "CARGO_PKG_AUTHORS": "",
        "CARGO_PKG_DESCRIPTION": package,
        "CARGO_PKG_NAME": package,
        "CARGO_PKG_VERSION": version,
        "CARGO_PKG_VERSION_MAJOR": version_parts[0],
        "CARGO_PKG_VERSION_MINOR": version_parts[1],
        "CARGO_PKG_VERSION_PATCH": version_parts[2],
        "CARGO_PKG_VERSION_PRE": pre,
    }

def _game_data():
    """The game data dump named by `-c wows.game_data=/abs/path`, or None.

    Buck does not track files outside the repository, so a build script that
    reads the dump reruns only when this path changes, not when the dump does.
    """
    return read_config("wows", "game_data", None)

def _buildscript_game_data_env():
    game_data = _game_data()
    if game_data != None:
        return {"WOWS_GAME_DATA": game_data}
    return {
        "WOWS_GAME_DATA": "$(location //build-support/no-game-data:versions_toml)",
        "WOWS_HERMETIC_BUILD": "1",
    }

def _test_game_data_env():
    game_data = _game_data()
    if game_data != None:
        return {"WOWS_GAME_DATA": game_data}
    return {}

def os_select(macos, linux, windows):
    """Select a value by target operating system.

    Mirrors the `[target.'cfg(target_os = ...)']` sections of a Cargo manifest so
    first-party targets can express the same platform-conditional dependencies
    and features that Cargo resolves from cfg predicates.
    """
    return select({
        "config//os/constraints:linux": linux,
        "config//os/constraints:macos": macos,
        "config//os/constraints:windows": windows,
    })

# Resources of the Linux GUI binaries, under the names wgc-ipc's
# `RelayBinaries::locate` looks up in a build tree. The launcher runs them in
# the game's Wine prefix.
LINUX_WINE_HELPER_RESOURCES = {
    "wgc-placeholder.exe": "//crates/wgc-placeholder:wgc_placeholder_bin",
    "wgc-relay.exe": "//crates/wgc-relay:wgc_relay_bin",
}

# Linux GUI binaries start under the host's dynamic loader, which resolves the
# graphics drivers and the libraries they link against through the host's
# ld.so.cache. The Nix loader the toolchain records by default searches only
# store paths. `-lld` stops rustc substituting its own lld wrapper, which adds a
# runpath to the Nix glibc, so the toolchain's ld.lld links and the binary
# carries no store path.
LINUX_GUI_RUSTC_FLAGS = [
    "-Clinker-features=-lld",
    "-Clink-arg=-Wl,--dynamic-linker=/lib64/ld-linux-x86-64.so.2",
]

def wasm_select(wasm, native):
    """Select a value for wasm32 (wt-web's target) or any native target.

    A wasm32 build carries the features and dependencies Cargo resolves for
    `cargo build -p wt-web --target wasm32-unknown-unknown`, which are not the
    ones the desktop applications ask for.
    """
    return select({
        "config//cpu/constraints:cpu[wasm32]": wasm,
        "DEFAULT": native,
    })

def _profile_rustc_flags():
    """Profile flags that apply to a final artifact rather than an rlib.

    Cargo's [profile.release] carries lto = "thin". rustc only honours -Clto
    when emitting an executable, so it cannot live in the toolchain's baseline
    rustc_flags; and the toolchain's rustc_binary_flags would additionally
    reach reindeer's build-script binaries, which Cargo never links with LTO.
    Omitting it entirely is what made Buck release binaries 25 to 40 percent
    larger than the Cargo ones they replaced.
    """
    return select({
        "toolchains//:release": ["-Clto=thin"],
        "DEFAULT": [],
    })

def native_binary_alias(name, actual):
    # The build mode comes from the configuration: `?release` on the command
    # line selects release, and no modifier is debug.
    native.alias(
        name = name,
        actual = actual,
        visibility = ["PUBLIC"],
    )

def workspace_buildscript(name, crate, package, version, edition = _DEFAULT_EDITION, deps = [], env = {}, srcs = None, rustc_flags = []):
    if srcs == None:
        srcs = glob(["**"], exclude = ["BUCK", "Cargo.lock"])

    build_name = name + "-build"
    run_name = name + "-run"
    # native, not cargo.rust_binary: build.rs is first-party code, and the cargo
    # wrapper would cap its lints to allow like a vendored crate's.
    native.rust_binary(
        name = build_name,
        srcs = srcs,
        crate = "build_script_build",
        crate_root = "build.rs",
        edition = edition,
        env = _cargo_env("build_script_build", package, version),
        rustc_flags = rustc_flags,
        visibility = [],
        deps = deps,
    )
    buildscript_run(
        name = run_name,
        buildscript_rule = ":" + build_name,
        package_name = package,
        version = version,
        local_manifest_dir = "src",
        env = _cargo_env("build_script_build", package, version) | _buildscript_game_data_env() | env,
        visibility = [],
    )
    return run_name

def workspace_library(name, crate, package, version, edition = _DEFAULT_EDITION, features = [], deps = [], buildscript = None, resources = [], rustc_flags = [], incoming_transition = None, target_compatible_with = []):
    env = _cargo_env(crate, package, version)
    if buildscript != None:
        env["OUT_DIR"] = "$(location :{}[out_dir])".format(buildscript)
        rustc_flags = ["@$(location :{}[rustc_flags])".format(buildscript)] + rustc_flags

    kwargs = {}
    if incoming_transition != None:
        kwargs["incoming_transition"] = incoming_transition
    if target_compatible_with:
        kwargs["target_compatible_with"] = target_compatible_with

    # native.rust_library, not cargo.rust_library: the cargo wrappers exist for
    # reindeer's vendored crates and prepend --cap-lints=allow, which silently
    # caps every first-party lint too and makes [clippy.json] always empty.
    native.rust_library(
        name = name,
        srcs = glob(["**"], exclude = ["BUCK", "Cargo.lock"]) + resources,
        doctests = False,
        crate = crate,
        crate_root = "src/lib.rs",
        edition = edition,
        env = env,
        features = features,
        rustc_flags = rustc_flags,
        resources = resources,
        visibility = ["PUBLIC"],
        deps = deps,
        **kwargs
    )

def workspace_test(name, crate, package, version, crate_root, edition = _DEFAULT_EDITION, features = [], deps = [], test_deps = [], buildscript = None, resources = [], run_env = {}, gui = False, incoming_transition = None, shards = {}):
    """The crate's own #[test] functions, as a Buck test target.

    test_deps are Cargo's [dev-dependencies]. A third-party one reaches
    //third-party/rust through build-support/buck/reindeer-features.

    `gui` links the test as the GUI binaries are, for tests that draw on the
    graphics device: under the Nix loader the host's Vulkan drivers cannot
    find the libraries they link against, and the device never opens.

    `shards` maps a shard's name to the test-name substrings it runs. Each
    shard is a test target of its own, `<name>_<shard>`, that runs the same
    binary in its own process; `<name>_rest` runs every test no shard names.
    A shard skips what an earlier one runs, so each test runs in exactly one.
    The whole test then carries the `sharded` label, which CI excludes.
    """
    env = _cargo_env(crate, package, version)
    rustc_flags = os_select(macos = [], linux = LINUX_GUI_RUSTC_FLAGS, windows = []) if gui else []
    if buildscript != None:
        env["OUT_DIR"] = "$(location :{}[out_dir])".format(buildscript)
        rustc_flags = rustc_flags + ["@$(location :{}[rustc_flags])".format(buildscript)]

    # Tests read fixtures through env!("CARGO_MANIFEST_DIR"), some of them
    # outside the crate, so it names the crate's source directory as under
    # Cargo rather than Buck's copy of its srcs. rustc_action makes the path
    # absolute.
    manifest = "_cargo_manifest"
    if not native.rule_exists(manifest):
        native.export_file(name = manifest, src = "Cargo.toml", mode = "reference", visibility = [])
    env["CARGO_MANIFEST_DIR"] = "$(location :{})/..".format(manifest)

    kwargs = {}
    if incoming_transition != None:
        kwargs["incoming_transition"] = incoming_transition
    if shards:
        kwargs["labels"] = [SHARDED_LABEL]

    native.rust_test(
        name = name,
        srcs = glob(["**"], exclude = ["BUCK", "Cargo.lock"]) + resources,
        crate = crate,
        crate_root = crate_root,
        edition = edition,
        env = env,
        # Tests run from the project root. insta otherwise runs `cargo
        # metadata` to find the root its snapshot paths are relative to.
        run_env = {
            "CARGO_MANIFEST_DIR": native.package_name(),
            "INSTA_WORKSPACE_ROOT": ".",
        } | _test_game_data_env() | run_env,
        features = features,
        rustc_flags = rustc_flags,
        resources = resources,
        visibility = ["PUBLIC"],
        deps = deps + test_deps,
        **kwargs
    )

    taken = []
    for shard, filters in shards.items():
        filtered_rust_test(name = "{}_{}".format(name, shard), test = ":" + name, filters = filters, skip = taken)
        taken = taken + filters
    if shards:
        filtered_rust_test(name = name + "_rest", test = ":" + name, filters = [], skip = taken)

# The label of a test that runs in shards; `buck2 test --exclude` it so its tests run once.
SHARDED_LABEL = "sharded"

def _filtered_rust_test_impl(ctx: AnalysisContext) -> list[Provider]:
    test = ctx.attrs.test[ExternalRunnerTestInfo]
    skips = []
    for skipped in ctx.attrs.skip:
        skips += ["--skip", skipped]
    return [
        DefaultInfo(),
        ExternalRunnerTestInfo(
            type = "rust",
            command = list(test.command) + ctx.attrs.filters + skips,
            env = test.env,
            run_from_project_root = True,
            use_project_relative_paths = True,
        ),
    ]

# The tests of a rust_test whose names hold any of `filters` and none of `skip`,
# as libtest filters them. No `filters` runs every test not skipped.
filtered_rust_test = rule(
    impl = _filtered_rust_test_impl,
    attrs = {
        "filters": attrs.list(attrs.string()),
        "skip": attrs.list(attrs.string()),
        "test": attrs.dep(providers = [ExternalRunnerTestInfo]),
    },
)

def workspace_integration_tests(package, version, library, deps = [], test_deps = [], edition = _DEFAULT_EDITION, features = [], exclude = [], run_env = {}, buildscript = None, gui = False):
    """One test target per file directly under tests/, as Cargo builds them.

    Each links `library`, the crate under test, as an integration test does.
    A test that reaches the network is marked #[ignore] in its source, so these
    run offline. `buildscript` gives the tests the package's build script cfgs,
    as Cargo does, which is what enables tests gated on game data.
    """
    for path in glob(["tests/*.rs"], exclude = exclude):
        stem = path.removeprefix("tests/").removesuffix(".rs")
        workspace_test(
            name = stem + "_test",
            crate = stem,
            crate_root = path,
            package = package,
            version = version,
            edition = edition,
            features = features,
            deps = [library] + deps,
            test_deps = test_deps,
            buildscript = buildscript,
            run_env = run_env,
            gui = gui,
        )

def workspace_binary(name, crate, package, version, crate_root, edition = _DEFAULT_EDITION, features = [], deps = [], buildscript = None, resources = [], rustc_flags = [], incoming_transition = None, target_compatible_with = []):
    env = _cargo_env(crate, package, version)
    if buildscript != None:
        env["OUT_DIR"] = "$(location :{}[out_dir])".format(buildscript)
        rustc_flags = ["@$(location :{}[rustc_flags])".format(buildscript)] + rustc_flags
    # Target flags last, so they can override the profile.
    rustc_flags = _profile_rustc_flags() + rustc_flags

    kwargs = {}
    if incoming_transition != None:
        kwargs["incoming_transition"] = incoming_transition
    if target_compatible_with:
        kwargs["target_compatible_with"] = target_compatible_with

    # See workspace_library: the cargo wrapper would cap lints to allow.
    native.rust_binary(
        name = name,
        srcs = glob(["**"], exclude = ["BUCK", "Cargo.lock"]),
        crate = crate,
        crate_root = crate_root,
        edition = edition,
        env = env,
        features = features,
        rustc_flags = rustc_flags,
        resources = resources,
        visibility = ["PUBLIC"],
        deps = deps,
        **kwargs
    )
