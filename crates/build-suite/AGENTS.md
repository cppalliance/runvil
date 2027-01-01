# build-suite

`build-suite` (`cargo suite`) stages prebuilt Runvil Suite components (`com.runvil.agent`, `com.runvil.agent.service`, `com.runvil.assistant`, `com.runvil.workshop`, and `com.runvil.teachpad`) into `RVSUITE1` offline payloads via `suite-payload` and combines them with the compiled `runvil-suite-installer` WebView stub across Windows, macOS, and Linux. Speech bundles stay on-demand downloads. Keep staging and macOS bundle assembly tested through the `CommandRunner` abstraction so unit tests stay fast and self-contained.
