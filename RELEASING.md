# Making a release

These steps are for the owner of the repository.

## Every time

1. Raise `version` in `Cargo.toml`, the version of `ntfly-core` in `crates/ntfly/Cargo.toml` and `crates/ntflyd/Cargo.toml`, `pkgver` in `packaging/arch/PKGBUILD`, and `Version` in `packaging/windows/ntfly.iss`. Run `cargo check` so that `Cargo.lock` follows. Add a `<release>` line at the top of the list in `data/io.github.zuusuuz.Ntfly.metainfo.xml`. If packages were added or updated, run `packaging/licences.py`. Write what is new into `docs/release-notes/<version>.md`; it becomes the text of the release. Merge this into `main`.
2. On GitHub, open **Actions**, choose **Release** on the left, then **Run workflow**, and **Run workflow** once more. It builds every package, tries the Linux ones on eleven distributions and the installer on Windows, and takes about half an hour.
3. Open **Releases**. There is a draft with all the files and their checksums, which only you can see. Read it, change the text if you like, and press **Publish release**.
4. If the Flatpak source is set up, it follows by itself: people who installed Ntfly from it get the update.

If something fails, nothing is released. Fix it and start the workflow again: a new draft replaces the old one.

## Once, for the Flatpak source

The source is a small website on GitHub Pages that Discover and GNOME Software ask for updates. The repository has to be public for it.

1. Under **Settings**, **Pages**, set **Source** to **GitHub Actions**.
2. Make a key that signs the packages, in a terminal on your own computer:

   ```sh
   gpg --batch --passphrase '' --quick-generate-key "Ntfly Flatpak" rsa4096 sign never
   gpg --armor --export-secret-keys "Ntfly Flatpak" > ntfly-flatpak-key.asc
   ```

3. Under **Settings**, **Secrets and variables**, **Actions**, press **New repository secret**. The name is `FLATPAK_KEY`, and the secret is the whole text of `ntfly-flatpak-key.asc`.
4. Keep a copy of that file in a safe place, such as a password manager, and delete it from the folder. Whoever has it can sign updates as Ntfly. If it gets lost, everybody has to install Ntfly from the source again.
5. The next release fills the source. For a release that is out already, start the workflow **Flatpak source** under **Actions**.
6. Under **Settings**, **Environments**, **github-pages**, press **Add deployment branch or tag rule**, change **Ref type** to **Tag**, and enter `v*`, because the workflow runs for the tag of a release. Keep the rule for `main`.
