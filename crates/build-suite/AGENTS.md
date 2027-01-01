# build-suite

`build-suite` (`cargo suite`) stages and builds offline Qt Installer Framework 4.11.1 installers for Runvil Suite across Windows, macOS, and Linux. It packages five components (`com.runvil.agent`, `com.runvil.agent.service`, `com.runvil.workshop`, `com.runvil.assistant`, and `com.runvil.teachpad`) from prebuilt assets without nested installers or speech bundles. Keep the Qt IFW version pin in sync with release workflows, and test staging and script generation through the `CommandRunner` abstraction so unit tests stay fast and self-contained.
