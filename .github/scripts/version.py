#!/usr/bin/env python3
"""Conventional commit and stable SemVer gates. Cargo.toml owns the version; both lock files
must agree with it."""
import argparse
import os
from pathlib import Path
import re
import subprocess
import tomllib

SEMVER = re.compile(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)")
CONVENTIONAL = re.compile(
    r"(?:feat|fix|docs|style|refactor|perf|test|build|ci|chore|revert)\([a-zA-Z0-9_./-]+\)!?: \S.*"
)
SUBJECT_LIMIT = 72
LOCKS = ("Cargo.lock", "fuzz/Cargo.lock")


def semver(value):
    match = SEMVER.fullmatch(value)
    if not match:
        raise ValueError(f"version must be stable major.minor.patch: {value}")
    return tuple(map(int, match.groups()))


def conventional(subject):
    if not CONVENTIONAL.fullmatch(subject):
        raise ValueError(f"commit/title must be a conventional commit with a scope: {subject}")
    if len(subject) > SUBJECT_LIMIT:
        raise ValueError(f"commit/title is over {SUBJECT_LIMIT} characters: {subject}")


def git(*arguments):
    return subprocess.check_output(["git", *arguments], text=True).strip()


def current():
    value = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
    semver(value)
    for path in LOCKS:
        lock = tomllib.loads(Path(path).read_text())
        versions = [entry["version"] for entry in lock["package"] if entry["name"] == "shimeji"]
        if versions != [value]:
            raise ValueError(f"{path} must agree with Cargo.toml; run cargo check next to it")
    return value


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=["current", "check", "commits"])
    parser.add_argument(
        "--base", help="the commit before the range; without it, commits reads all of history"
    )
    parser.add_argument("--head", default="HEAD")
    args = parser.parse_args()
    version = current()
    if args.action == "current":
        print(version)
        return
    if args.action == "check":
        if "no-release" in os.environ.get("LABELS", "").split(","):
            print("no-release: version bump exempted")
            return
        if not args.base:
            parser.error("check requires --base")
        previous = tomllib.loads(git("show", f"{args.base}:Cargo.toml"))["package"]["version"]
        if semver(version) <= semver(previous):
            raise ValueError(
                f"version must increase from {previous}, or the pull request carry the "
                f"no-release label; got {version}"
            )
        print(f"version: {previous} -> {version}")
        return
    title = os.environ.get("PR_TITLE")
    if title:
        conventional(title)
    based = args.base and set(args.base) != {"0"}
    commits = f"{args.base}..{args.head}" if based else args.head
    subjects = git("log", "--no-merges", "--format=%s", commits).splitlines()
    for subject in subjects:
        conventional(subject)
    print(f"conventional commits: {len(subjects)} valid")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, subprocess.CalledProcessError) as error:
        raise SystemExit(f"::error::{error}") from error
