# Keys, model roles, and local models with Unsloth

Runvil Agent keeps every API key, custom endpoint, and model role in one local browser console backed by your OS keyring. Set up your providers once, assign five roles, and swap between cloud and local models without rewriting your prompts.

## Open the Credentials Console

From a terminal, launch the console:

```sh
runvil auth
```

Your browser opens the **Runvil Credentials** app (running locally on your machine). Everything you save goes directly into Windows Credential Manager, macOS Keychain, or Linux Secret Service, with an encrypted fallback vault on headless machines.

If you edit settings while the Runvil background service is already running, let active jobs finish and restart the service so it loads the updated credentials and role bindings.

## Add cloud providers and test them

1. Pick a provider in the sidebar (for example Anthropic, OpenAI, Google Gemini, OpenRouter, xAI, DeepSeek, Groq, Mistral, or Cohere).
2. Paste your API key, then click **Save**.
3. Click **Test** to verify the key against the provider before using it in a prompt. You can also click **Test Configured** in the top bar to probe every configured provider at once.
4. When you finish editing, click **Done**. The console waits for any pending saves to complete before closing.

### 1-click OpenRouter sign-in

If you use OpenRouter, you do not need to copy an API key manually. Open the OpenRouter card in the console and click **Connect OpenRouter (OAuth)** to authorize in your browser and save a minted key automatically via PKCE. You can also start the same flow from the terminal with `runvil auth login openrouter`.

## Assign your five model roles

Prompts reference roles instead of hardcoding provider or model names. Open the roles section of the console, pick a model for each role you want to customize, and click **Save Roles**:

- `default` - primary model and automatic fallback for any unassigned role.
- `strong` - hard reasoning, synthesis, and complex judgment.
- `fast` - low-latency classification, scouts, and extraction.
- `small` - lightweight or local workers such as Unsloth or RunPod.
- `creative` - open-ended drafting and prose generation.

A common setup pairs a frontier model for `strong`, a fast cloud model for `fast`, and a local Unsloth model for `small`. Leaving any other role blank tells it to inherit `default`.

## Run local models with Unsloth Desktop

Runvil connects directly to Unsloth's local OpenAI-compatible server so you can run prompts on your own hardware.

1. **Download and install Unsloth** from [unsloth.ai](https://unsloth.ai/).
2. **Start a local model** in Unsloth Desktop so its local API server is running. By default, Runvil expects the API root at `http://127.0.0.1:8888/v1`.
3. **Open the Unsloth card** in the Runvil Credentials Console (you can jump straight to it with `runvil auth --focus unsloth`).
4. **Enter the endpoint and token** - confirm the Base URL matches the server address shown in Unsloth (change it if you run on another port). If Unsloth requires a local auth token, paste it into the key field; if your loopback server allows keyless local access, you can leave the key blank.
5. **Save and test** - click **Save**, then click **Test** to confirm Runvil can reach your local server and discover the loaded model.
6. **Select your local model** - choose `unsloth/<model>` in the role picker (for example, bind `small` or `default` to your loaded model) and click **Save Roles**. Runvil also recognizes `unsloth-studio/<model>` and `unsloth-desktop/<model>` as aliases for `unsloth/<model>`.

If you prefer not to edit the console, you can point Runvil at a different local port by setting `UNSLOTH_BASE_URL` (for example `http://127.0.0.1:9999/v1`) in your environment.

## Add other local or custom endpoints

To connect RunPod or another OpenAI-, Anthropic-, or Gemini-compatible server, add a custom endpoint in the same Credentials Console and pick its dialect, Base URL, and optional API key. Your prompts can then bind to `<endpoint-id>/<model>` in any role.

If your prompts use web search, add a Brave Search key under **Search & Downloads** in the same console. Click **Done** when everything tests green, and return to your coding harness to run prompts.
