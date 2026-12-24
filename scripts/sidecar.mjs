#!/usr/bin/env node
// Build the audio host and put it where Tauri looks for an external binary:
// `src-tauri/binaries/edo-host-<target-triple>` (plus `.exe` on Windows).
//
// Tauri requires the triple suffix, and it copies the file next to the app as a
// plain `edo-host` (`edo-host.exe` on Windows). The shell looks for exactly that
// name, so this script is the one place the two halves agree.
//
// macOS builds both slices and joins them, because `host_arch` can relaunch the
// host under Rosetta for an Intel-only plugin editor. Linux also builds the
// x86_64 Windows host (`edo-host-wine.exe`) that the app runs through Wine to
// load Windows VST2 DLLs. Other platforms build their own target only.
//
// Run it with `bun run app:sync-sidecar` (or `bun scripts/sidecar.mjs`).

import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const native = join(root, "native");
const outDir = join(root, "src-tauri", "binaries");
const exe = process.platform === "win32" ? ".exe" : "";

function run(command, args, options = {}) {
  console.log(`sidecar: ${command} ${args.join(" ")}`);
  execFileSync(command, args, { stdio: "inherit", ...options });
}

function hostTriple(command, args, options = {}) {
  const out = execFileSync(command, [...args, "-vV"], {
    encoding: "utf8",
    ...options,
  });
  const host = /^host: (.+)$/m.exec(out)?.[1]?.trim();
  if (!host) throw new Error("sidecar: could not read the Rust host triple");
  return host;
}

function copy(src, name) {
  const dest = join(outDir, name);
  copyFileSync(src, dest);
  return dest;
}

mkdirSync(outDir, { recursive: true });

if (process.platform === "darwin") {
  // Homebrew's Rust ships only its host standard library, so the cross build
  // goes through rustup's toolchain, and names that toolchain's rustc so the
  // cargo proxy cannot pick whichever `rustc` PATH finds first.
  const rustup = "rustup";
  const rustc = execFileSync(rustup, ["which", "--toolchain", "stable", "rustc"], {
    encoding: "utf8",
  }).trim();
  const env = { ...process.env, RUSTC: rustc };
  const targets = ["aarch64-apple-darwin", "x86_64-apple-darwin"];
  for (const target of targets) {
    run(
      rustup,
      ["run", "stable", "cargo", "build", "--release", "--locked", "--target", target],
      { cwd: native, env },
    );
  }
  const triple = hostTriple(rustup, ["run", "stable", "rustc"], { env });
  const out = join(outDir, `edo-host-${triple}`);
  run("lipo", [
    "-create",
    "-output",
    out,
    ...targets.map((target) => join(native, "target", target, "release", "edo-host")),
  ]);
  // A universal build asks for each slice's name and for the universal name.
  // The one file already carries both slices, so it is copied under each.
  for (const name of [...targets, "universal-apple-darwin"]) {
    if (`edo-host-${name}` !== `edo-host-${triple}`) {
      copy(out, `edo-host-${name}`);
    }
  }
  const archs = execFileSync("lipo", ["-archs", out], { encoding: "utf8" }).trim();
  console.log(`sidecar: ${archs} -> ${out} (+ per-target copies)`);
} else {
  run("cargo", ["build", "--release", "--locked"], { cwd: native });
  const triple = hostTriple("rustc", []);
  const src = join(native, "target", "release", `edo-host${exe}`);
  if (!existsSync(src)) {
    throw new Error(`sidecar: ${src} is missing after the build`);
  }
  const dest = copy(src, `edo-host-${triple}${exe}`);
  console.log(`sidecar: ${dest} (${statSync(dest).size} bytes)`);
  if (process.platform === "linux") {
    // Tauri looks for externalBin entries with the Linux target triple after
    // the name, so this file is named `edo-host-wine.exe-<linux-triple>` and
    // is installed next to `daruma` as `edo-host-wine.exe`.
    const wineTarget = "x86_64-pc-windows-gnu";
    run("cargo", ["build", "--release", "--locked", "--target", wineTarget], {
      cwd: native,
    });
    const wineSrc = join(native, "target", wineTarget, "release", "edo-host.exe");
    if (!existsSync(wineSrc)) {
      throw new Error(`sidecar: ${wineSrc} is missing after the Windows build`);
    }
    const wineDest = copy(wineSrc, `edo-host-wine.exe-${triple}`);
    console.log(`sidecar: ${wineDest} (${statSync(wineDest).size} bytes)`);
  }
}
