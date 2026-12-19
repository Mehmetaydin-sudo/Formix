# Homebrew Formula for Formix IDE (macOS arm64 & Linux x86_64)
# Publish in a `homebrew-formix` tap repository as `Formula/formix.rb`,
# replacing sha256 values from the published GitHub Release `SHA256SUMS.txt`.
class Formix < Formula
  desc "Universal Rust IDE & Drag-and-Drop Visual Form Designer (egui, Avalonia, GTK4, PySide6, Web)"
  homepage "https://mehmetaydin-sudo.github.io/Formix/"
  version "1.2.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Mehmetaydin-sudo/Formix/releases/download/v1.2.0/formix-macos-arm64.tar.gz"
      sha256 "f4c8a9d9661389928b8a4b6203f824b6bdd9d8535635b4257d24cacf1010c1a0"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/Mehmetaydin-sudo/Formix/releases/download/v1.2.0/formix-linux-x86_64.tar.gz"
      sha256 "3dbab642ab627cd9dd5e4cef24a363018926932b77fe7525dbe9d52ec708aa52"
    end
  end

  def install
    libexec.install "formix", "profiles"
    bin.install_symlink libexec/"formix" => "formix"
    doc.install "README.md" if File.exist?("README.md")
  end

  test do
    assert_predicate bin/"formix", :executable?
  end
end
