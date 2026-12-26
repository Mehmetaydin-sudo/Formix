# Homebrew Formula for Formix IDE (macOS arm64 & Linux x86_64)
# Publish in a `homebrew-formix` tap repository as `Formula/formix.rb`,
# replacing sha256 values from the published GitHub Release `SHA256SUMS.txt`.
class Formix < Formula
  desc "Universal Rust IDE, Headless CLI & Visual Form Designer (10 native/web targets)"
  homepage "https://mehmetaydin-sudo.github.io/Formix/"
  version "1.8.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Mehmetaydin-sudo/Formix/releases/download/v1.8.0/formix-macos-arm64.tar.gz"
      sha256 "4437cd85112e546b2574ae2773a783cd2b25c3de1272348cb80ccc3ca3101fff"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/Mehmetaydin-sudo/Formix/releases/download/v1.8.0/formix-linux-x86_64.tar.gz"
      sha256 "b24266a530c737faac774bb043c98466c86f05c8ca87183e4c90a3912ec1448e"
    end
  end

  def install
    libexec.install "formix", "profiles"
    bin.install_symlink libexec/"formix" => "formix"
    if File.exist?("formix-cli")
      libexec.install "formix-cli"
      bin.install_symlink libexec/"formix-cli" => "formix-cli"
    end
    doc.install "README.md" if File.exist?("README.md")
  end

  test do
    assert_predicate bin/"formix", :executable?
    assert_match "formix-cli", shell_output("#{bin}/formix-cli --help") if (bin/"formix-cli").exist?
  end
end
