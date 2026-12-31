# Builds rclinc on your computer. Homebrew looks for it in this directory, because this
# repository is its own tap; docs/INSTALL.md has the commands.
#
# `scripts/update-formula.sh <tag>` adds the address and checksum of a version below
# `homepage`. Until then, only `brew install --HEAD` works.
class Rclinc < Formula
  desc "Share the text clipboard between your own computers"
  homepage "https://github.com/vito-lin-dev/rclinc"
  url "https://github.com/vito-lin-dev/rclinc/archive/refs/tags/v0.2.0.tar.gz"
  sha256 "b0b64e4b49299e615a76a3a2818819d9eaa2f128ebbc91d2538c41c80c9b29e8"
  license any_of: ["MIT", "Apache-2.0"]
  head "https://github.com/vito-lin-dev/rclinc.git", branch: "main"

  depends_on "rust" => :build

  def install
    system "cargo", "install", "--bin", "rclinc", *std_cargo_args(path: "crates/rclinc-daemon")
  end

  def caveats
    <<~EOS
      Start rclinc now and at every login with
        rclinc service install
      After an update, restart it with
        rclinc service install --replace
    EOS
  end

  test do
    data = testpath/"data"
    system bin/"rclinc", "--data-dir", data, "init", "--name", "test"
    assert_match "NOT RUNNING", shell_output("#{bin}/rclinc --data-dir #{data} doctor", 1)
  end
end
