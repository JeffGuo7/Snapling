# Snapling

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

This repository contains the Rust desktop app. Its public web companion follows the static HTML, CSS and JavaScript approach of the existing Snapling plugin directory on GitHub Pages. The desktop program and the website do not depend on the video tools.

## Users

People reading a second language in documents and screenshots want to understand a selection in context. Windows users also look for quick local tools, and plugin authors share small utilities with the community. The website is read on phones as well as desktops.

## Product Purpose

Use the middle mouse button to see a translation next to a selection. Translate a captured image in place. Find a tool with Alt + Q. Keep the default set small and add tools as needed.

## Positioning

With no selection the same gesture opens the launcher. The screenshot tool can put the translation where the original words were, with a plain text fallback. The user chooses their model provider.

## Operating Context

The main desktop target is Windows x64. The site should let a first-time visitor understand the gestures, find the installer or source code, learn what is sent to a provider and find the separate community plugin catalog.

## Capabilities and Constraints

The app supports Simplified Chinese, US English, Japanese and Korean in the 0.9.0 source tree. Always identify the public installer separately when it differs. Translation via Pi needs a configured provider and may cost money. A normal capture stays on the device. Most screenshot translation sends recognized text, and sending the selected image requires explicit consent. The website uses fixed examples and never needs a user's text, screenshot or provider credentials.

## Brand Commitments

Use the existing Snapling swift mark and teal palette. The primary name is 轻划 in Chinese and Snapling internationally. Keep instructions concise, factual and easy to act on.

## Evidence on Hand

The four READMEs, CHANGELOG.md, assets/swift.svg, previews/, the native interface and the public plugin repository contain working product examples. Use synthetic text and media without personal documents. The MIT license covers the project's own code. Third-party notices remain separate.

## Product Principles

- Show the interaction where the reader needs it.
- Make optional tools discoverable without filling the default launcher.
- Explain version and privacy differences before installation.
- Keep the public surface useful with a keyboard, reduced motion or a slow connection.
