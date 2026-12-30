#!/usr/bin/env bash
# Build the Android app the way F-Droid does, from the draft recipe in docs/release/.
# Runs as root inside F-Droid's own build image, and compiles the whole engine.
# It follows the "fdroid build" job of https://gitlab.com/fdroid/fdroiddata/-/blob/master/.gitlab-ci.yml
# Usage: builds/try_fdroid.sh <full commit, already pushed to the public repository>
set -eo pipefail

app=io.github.nbbshaw.slagfall
commit="$1"
[[ "$commit" =~ ^[0-9a-f]{40}$ ]] || { echo "Give the full 40-character commit."; exit 1; }
recipe="$(cd "$(dirname "$0")/.." && pwd)/docs/release/$app.yml"
code="$(sed -n 's/^    versionCode: //p' "$recipe")"

# The image's own settings, such as $home_vagrant and $fdroidserver.
source /etc/profile.d/bsenv.sh

apt-get update
apt-get install -y sudo openjdk-21-jdk-headless
update-alternatives --set java /usr/lib/jvm/java-21-openjdk-amd64/bin/java
rm -rf "$fdroidserver"
git clone --depth 1 https://gitlab.com/fdroid/fdroidserver.git "$fdroidserver"

# "fdroid build" works in the folder that holds metadata/ and srclibs/.
data="$home_vagrant/data"
git clone --depth 1 https://gitlab.com/fdroid/fdroiddata.git "$data"
sed "s/^    commit: 0*$/    commit: $commit/" "$recipe" > "$data/metadata/$app.yml"
grep -q "commit: $commit" "$data/metadata/$app.yml"
mkdir -p "$data"/{build,logs,tmp,unsigned} "$home_vagrant"/{.android,.gradle}
chown -R vagrant "$home_vagrant" "$fdroidserver"

fdroid() {
  sudo --preserve-env --user vagrant env -u CI HOME="$home_vagrant" GRADLE_USER_HOME="$home_vagrant/.gradle" \
    PATH="$fdroidserver:$(sudo --user vagrant -i printenv PATH)" PYTHONPATH="$fdroidserver:$fdroidserver/examples" \
    PYTHONUNBUFFERED=true serverwebroot=/tmp fdroid "$@"
}
cd "$data"
fdroid lint "$app" || echo "The recipe has style problems, listed above."
fdroid fetchsrclibs "$app:$code" --verbose
# --on-server also removes sudo after the recipe has used it.
fdroid build --verbose --test --refresh-scanner --on-server --no-tarball "$app:$code"

apk="$data/tmp/${app}_$code.apk"
python3 - "$apk" <<'P'
import hashlib, sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as apk:
    libraries = [name for name in apk.namelist() if name.endswith(".so")]
    for name in libraries:
        print(hashlib.sha256(apk.read(name)).hexdigest(), name)
for wanted in ("libgodot_android.so", "slagfall"):
    if not any(name.startswith("lib/arm64-v8a/") and wanted in name for name in libraries):
        sys.exit(f"The app has no {wanted} library.")
P
sha256sum "$apk"
