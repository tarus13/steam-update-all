# Homebrew recipe for Steam Update All. Published in the tarus13/homebrew-tap repository as
# Formula/steam-update-all.rb; update version and sha256 for every release.
class SteamUpdateAll < Formula
  desc "Update All button for the Steam client's Downloads page (desktop and Big Picture)"
  homepage "https://github.com/tarus13/steam-update-all"
  url "https://github.com/tarus13/steam-update-all/releases/download/vVERSION/steam-update-all-VERSION-linux"
  version "VERSION"
  sha256 "SHA256"
  license "MIT"

  depends_on :linux

  def install
    bin.install "steam-update-all-VERSION-linux" => "steam-update-all"
  end

  def caveats
    <<~EOS
      Turn the Update All button on for your user with:
        steam-update-all install
      Then fully quit Steam (Steam menu > Exit) and open it again.
      Before uninstalling, run: steam-update-all uninstall
    EOS
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/steam-update-all --version")
  end
end
