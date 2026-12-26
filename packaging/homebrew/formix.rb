# Homebrew Formula for Formix IDE (macOS arm64 & Linux x86_64)
# Publish in a `homebrew-formix` tap repository as `Formula/formix.rb`,
# replacing sha256 values from the published GitHub Release `SHA256SUMS.txt`.
class Formix < Formula
  desc "Universal Rust IDE, Headless CLI & Visual Form Designer (8 native/web targets)"
  homepage "https://mehmetaydin-sudo.github.io/Formix/"
  version "1.5.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Mehmetaydin-sudo/Formix/releases/download/v1.5.0/formix-macos-arm64.tar.gz"
      sha256 "6a18c315a98b428004d531b2312a6720337086f65153f693257fed48228cc18d"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/Mehmetaydin-sudo/Formix/releases/download/v1.5.0/formix-linux-x86_64.tar.gz"
      sha256 "013b7900a53f08cec36b62000a7ca45f95adca1bf03d5c5454ca75fdaab8394a"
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
