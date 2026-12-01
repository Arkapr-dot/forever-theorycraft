# Windows distribution notices

The installer build collects text from the locked Windows Rust dependency graph, the frontend packages bundled by Vite, the Rust standard library distribution and the WebView2 SDK loader. Each Rust package entry links to its exact, unmodified source archive. Both locally bundled font families use the SIL Open Font License. The window glyph, interface icons and empty sheet illustration are original generic elements. This directory covers third-party terms.

Some packages omit license text present upstream. The build uses the following local copies.

| Local text | Applies to | Source |
| --- | --- | --- |
| alloc-stdlib.txt | alloc-stdlib 0.3.0 | [BSD text at the crate revision](https://github.com/dropbox/rust-alloc-no-stdlib/blob/0a81fd6928ea3b33c8cd484aa4575d50ffb98012/LICENSE) |
| MPL-2.0.txt | selectors 0.41.0 | [Source and MPL declaration](https://github.com/servo/stylo/tree/34d25f741765a0bdb894f8271852e633299352d8/selectors) · [License](https://www.mozilla.org/MPL/2.0/) |
| webview2-rs.txt | webview2-com, webview2-com-sys and webview2-com-macros | [Bindings license](https://github.com/wravery/webview2-rs/blob/edc2caf886175ccaebe86078c9cfe1ae2a187328/LICENSE) · [Macro crate revision](https://github.com/wravery/webview2-rs/blob/dffa41a8a46d3f5565eefbff2de57d38d399f158/LICENSE) |
| WebView2-LICENSE.txt and WebView2-NOTICE.txt | Native loader carried by the bindings | [SDK package 1.0.3800.47](https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3800.47) · [Bindings SDK version](https://github.com/wravery/webview2-rs/blob/edc2caf886175ccaebe86078c9cfe1ae2a187328/README.md) |

Review changes to the lockfiles, runtime package list, native loaders, font assets and fallback texts together. The Microsoft Evergreen WebView2 Runtime is a separately installed platform prerequisite.
