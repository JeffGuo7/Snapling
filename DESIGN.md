---
name: Snapling Website
description: A multilingual guide to translating a selection where it appears.
colors:
  pine: "#006e60"
  pine-hover: "#00594e"
  leaf: "#077f70"
  copy: "#057c6e"
  mint: "#89f8d9"
  mint-hover: "#acffe6"
  highlight: "#90efd3"
  mist: "#e3f6ef"
  ink: "#082f36"
  muted: "#4c6166"
  paper: "#fcfdf9"
  panel: "#ffffff"
  panel-ink: "#172c40"
  focus: "#006dca"
typography:
  display:
    fontFamily: 'Manrope, NotoSC, "PingFang SC", "Microsoft YaHei", sans-serif'
    fontSize: "clamp(3.25rem, 5.5vw, 5.35rem)"
    fontWeight: 800
    lineHeight: 1.16
    letterSpacing: "-.022em"
  headline:
    fontFamily: 'Manrope, NotoSC, "PingFang SC", "Microsoft YaHei", sans-serif'
    fontSize: "clamp(2.4rem, 4vw, 3.8rem)"
    fontWeight: 800
    lineHeight: 1.21
    letterSpacing: "-.022em"
  title:
    fontFamily: 'Manrope, "PingFang SC", "Microsoft YaHei", "Yu Gothic UI", "Malgun Gothic", system-ui, sans-serif'
    fontSize: "1.32rem"
    fontWeight: 700
    lineHeight: 1.4
  body:
    fontFamily: 'Manrope, "PingFang SC", "Microsoft YaHei", "Yu Gothic UI", "Malgun Gothic", system-ui, sans-serif'
    fontSize: "100%"
    fontWeight: 500
    lineHeight: 1.7
  label:
    fontFamily: 'Manrope, "PingFang SC", "Microsoft YaHei", "Yu Gothic UI", "Malgun Gothic", system-ui, sans-serif'
    fontSize: ".96rem"
    fontWeight: 650
    lineHeight: 1.7
  source:
    fontFamily: 'Georgia, "Times New Roman", serif'
    fontSize: "clamp(1.22rem, 1.79vw, 1.76rem)"
    fontWeight: 500
    lineHeight: 1.5
    letterSpacing: "-.025em"
  answer:
    fontFamily: '"Segoe UI", "Microsoft YaHei UI", "Yu Gothic UI", "Malgun Gothic", sans-serif'
    fontSize: "1.286rem"
    fontWeight: 400
    lineHeight: 1.55
rounded:
  highlight: "2px"
  field: "4px"
  key: "6px"
  menu-item: "9px"
  result: "12px"
  action: "13px"
  menu: "14px"
  film: "18px"
  panel: "19px"
spacing:
  gutters: "clamp(24px, 7.6vw, 168px)"
  section: "clamp(5.2rem, 8.3vw, 8rem)"
  columns: "clamp(48px, 8vw, 136px)"
  stacked: "2.45rem"
  inset: "12px"
  icon: "10px"
components:
  download:
    backgroundColor: "{colors.pine}"
    textColor: "{colors.panel}"
    rounded: "{rounded.action}"
    padding: ".95em 1.48em"
  download-hover:
    backgroundColor: "{colors.pine-hover}"
  watch:
    textColor: "{colors.ink}"
  watch-hover:
    textColor: "{colors.pine}"
  translate-ticket:
    backgroundColor: "{colors.mint}"
    textColor: "{colors.ink}"
    rounded: "{rounded.action}"
    padding: ".72em 1.1em"
  translate-ticket-hover:
    backgroundColor: "{colors.mint-hover}"
  copy-answer:
    backgroundColor: "{colors.copy}"
    textColor: "{colors.panel}"
    rounded: "{rounded.action}"
    padding: "0 15px"
  copy-answer-hover:
    backgroundColor: "{colors.pine-hover}"
  language-option:
    typography: "{typography.label}"
    rounded: "{rounded.menu-item}"
    padding: "0 16px"
  language-option-current:
    backgroundColor: "{colors.mist}"
    textColor: "{colors.pine}"
  selected-text:
    backgroundColor: "{colors.highlight}"
    textColor: "{colors.ink}"
    typography: "{typography.source}"
    rounded: "{rounded.highlight}"
    padding: ".05em .34em .12em"
  translation-panel:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.panel-ink}"
    rounded: "{rounded.panel}"
  search-field:
    textColor: "{colors.panel-ink}"
    rounded: "{rounded.field}"
    width: "100%"
---

# Design System: Snapling Website

## Overview

**Creative North Star: "An illustrated rail journey"**

These guidelines cover the Snapling website. The alpine railway gives a sentence about the last train a setting. Readers can select the sentence, read its translation and recognize the same landscape on a ticket.

Use the swift mark with 轻划 in Chinese and Snapling internationally. Set the website copy directly on the page. Give the interactive examples the familiar white surfaces and typography of a Windows utility.

**Key Characteristics:**

- A continuous landscape with open sky behind the headline.
- A highlighted sentence paired with a readable translation.
- Short instructions beside working examples.

## Colors

**Primary.** Pine marks downloads, links and heading emphasis. Leaf identifies the language pair and the train time. Mint carries the main action on dark ink.

**Secondary.** The selection highlight follows the source text. Mist marks the current language. Use blue for keyboard focus on light backgrounds.

**Neutral.** Ink anchors headings and the dark ticket section. Paper separates the white launcher from the page. Muted text carries secondary information such as footer links.

**The Contrast Rule.** Pair white text with pine and ink text with mint. Switch the focus outline to mint on the dark section.

## Typography

The tokens describe the Chinese desktop page. Manrope supplies Latin text. Headings pair it with NotoSC, NotoJP or NotoKR according to the page language. English headings use tighter tracking (−0.04em). Preserve strict Japanese line breaks and Korean word boundaries.

Keep the main heading to two balanced lines. Use the smaller headline for section openings and the title for release details. Give instructions more leading (1.86) than body text. Set English samples in italic Georgia and Chinese samples in upright Microsoft YaHei.

**The Reading Rule.** Keep the translation in the native UI typeface and let the reader change its size independently of the page.

## Layout

Center the page within 1240px. Pair the introduction and translation in two columns (1.08fr and 0.92fr). Alternate text and examples below. Keep the train visible below the controls by anchoring the landscape near the bottom right.

At 955px and below, use equal columns. At 820px and below, stack the instructions before each example in a column up to 648px wide. Center the introduction and fade the landscape into the sky. At 575px and below, reduce section padding to 4rem and keep at least 16px at each edge.

## Elevation & Depth

Use soft shadows beneath the translation, launcher, ticket and open language menu. The download gets a smaller shadow. The film dialog sits above a dark backdrop. Keep instructions and questions flat, with thin dividers between questions.

## Shapes

Give the large white panels the broadest corners. Use tighter curves for actions, result rows and keyboard keys. Scale the ticket corners with its width (3.34cqw) and align the side notches with the split between the illustration and travel details (64.6%).

## Components

- **Navigation.** The language menu uses native disclosure and four links. Keep its accessible name when the label folds away on narrow screens.
- **Actions.** Pair a solid Windows download with a plain play link. Show the installer version nearby. Load the localized film on demand and return focus to its trigger on close.
- **Selection.** Keep the answer directly below its source. Support tap, keyboard activation and middle click on the example. Leave the answer selectable if copying fails.
- **Ticket.** The button, ticket and local T shortcut switch the labels in place. Hold the numbers and illustration steady.
- **Launcher.** Keep the search field and results in one panel. Support arrow keys, Enter and Escape. Link to the full catalog when there are no matches.
- **Feedback.** Keep a visible focus outline (3px, usually offset 5px). Run the selection sweep and ticket reveal only when the reader allows motion.

## Do's and Don'ts

- **Do** check all four languages at phone and desktop widths.
- **Do** keep the example, download and plugin links readable without JavaScript.
- **Don't** embed translatable text in the landscape.
- **Don't** intercept middle clicks outside the translation example.
