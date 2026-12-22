// Build the native library for Android devices, and for this computer so that
// the Kotlin tests can run without a device.
//
//   node scripts/build-android.mjs [host] [arm64-v8a] [x86_64]
//
// Needs the Rust targets, and an Android NDK (r23 or later) for devices.
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, statSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const module = join(root, "native/android/interactive-ui");
const API = 26; // Keep equal to minSdk.
const ABIS = {
  "arm64-v8a": "aarch64-linux-android",
  x86_64: "x86_64-linux-android",
};

function fail(message) {
  console.error(message);
  process.exit(1);
}

function run(command, args, env = {}) {
  const done = spawnSync(command, args, { cwd: root, stdio: "inherit", env: { ...process.env, ...env } });
  if (done.status !== 0) fail(`${command} failed${done.error ? `: ${done.error.message}` : ""}`);
}

function ndk() {
  const given = process.env.ANDROID_NDK_HOME ?? process.env.ANDROID_NDK_LATEST_HOME;
  if (given) return given;
  const sdk = process.env.ANDROID_HOME ?? join(homedir(), "Android/Sdk");
  const versions = existsSync(join(sdk, "ndk")) ? readdirSync(join(sdk, "ndk")) : [];
  versions.sort((a, b) => a.localeCompare(b, undefined, { numeric: true }));
  return versions.length > 0 ? join(sdk, "ndk", versions.at(-1)) : fail("No Android NDK found; set ANDROID_NDK_HOME");
}

/** Compile the core as a static library and return its path. */
function core(target, env = {}) {
  const toolchain = process.env.RUST_TOOLCHAIN ? [`+${process.env.RUST_TOOLCHAIN}`] : [];
  const args = ["rustc", "-p", "interactive-ui-bridge", "--lib", "--crate-type", "staticlib"];
  args.push("--features", "c-api", "--profile", "android", "--locked");
  if (target) args.push("--target", target);
  run("cargo", [...toolchain, ...args], env);
  return join(root, "target", target ?? "", "android", "libinteractive_ui_bridge.a");
}

function link(clang, library, out, extra) {
  mkdirSync(join(out, ".."), { recursive: true });
  run(clang, [
    ...["-shared", "-O2", "-fPIC", "-fvisibility=hidden", "-Wall", "-Wextra", "-Werror"],
    ...["-fstack-protector-strong", "-D_FORTIFY_SOURCE=2"],
    ...["-I", join(root, "crates/bridge/include"), join(module, "src/main/cpp/jni.c"), library],
    // Only the JNI functions are visible from outside.
    ...["-Wl,--exclude-libs,ALL", "-Wl,--gc-sections", "-Wl,-z,relro,-z,now", "-Wl,--no-undefined", "-s"],
    ...["-Wl,-soname,libinteractiveui.so", "-o", out, ...extra],
  ]);
  console.log(`${out.slice(root.length)}: ${(statSync(out).size / 1024).toFixed(0)} KiB`);
}

const wanted = process.argv.slice(2);
for (const abi of wanted.length > 0 ? wanted : ["host", ...Object.keys(ABIS)]) {
  if (abi === "host") {
    const include = join(process.env.JAVA_HOME ?? "/usr/lib/jvm/default-java", "include");
    if (!existsSync(join(include, "jni.h"))) fail("No JDK with jni.h found; set JAVA_HOME");
    link(process.env.CC ?? "cc", core(null), join(module, "build/host/libinteractiveui.so"), [
      ...["-I", include, "-I", join(include, "linux"), "-lpthread", "-ldl", "-lm"],
    ]);
    continue;
  }
  const target = ABIS[abi] ?? fail(`Unknown ABI ${abi}`);
  const clang = join(ndk(), "toolchains/llvm/prebuilt/linux-x86_64/bin", `${target}${API}-clang`);
  const variable = `CARGO_TARGET_${target.toUpperCase().replaceAll("-", "_")}_LINKER`;
  link(clang, core(target, { [variable]: clang }), join(module, "src/main/jniLibs", abi, "libinteractiveui.so"), [
    // Devices with 16 KiB memory pages cannot load libraries aligned to 4 KiB.
    ...["-Wl,-z,max-page-size=16384", "-ldl", "-lm"],
  ]);
}
