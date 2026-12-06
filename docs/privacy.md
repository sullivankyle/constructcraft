---
title: Privacy Policy
description: What ConstructCraft and constructcraft.net collect (almost nothing) and which services the app contacts, and when.
---

# Privacy Policy

[Português](privacy.pt-BR.md)

*Last updated: 2 December 2026*

This policy covers the ConstructCraft desktop application (`constructcraft`), its command line (`ccad`, including its MCP server), every edition of them (the installers, the portable archive, the Linux and macOS packages and the Microsoft Store package) and this website, constructcraft.net.

ConstructCraft is free and open source software. It has no user accounts, no telemetry, no analytics, no advertising and no tracking. Your projects and files stay on your computer: the app never uploads them anywhere. The whole source code is public on [GitHub](https://github.com/francisreboucas/constructcraft), so anyone can check what this page says.

## What stays on your computer

The app keeps these files in your user profile, on your computer only:

- your preferences (language, theme, recent files and similar settings);
- recovery copies of open projects, to restore your work after a crash;
- a crash log (`crash.log`), which helps you report a problem if you choose to;
- caches: downloaded components, plugin files, compressed model data.

None of them is ever sent by the app. If you attach a crash log or a project to a bug report, you decide what to share, and the report is public on GitHub.

## When the app goes online

The app connects to the internet only for the features below, and only to the services named here. Every request is made over HTTPS and sends the app's name and version (`ConstructCraft/<version>`) as its User-Agent. As with any internet connection, the service you contact sees your IP address; what it does with it is governed by its own privacy policy, linked below.

| Feature | Service contacted | What it receives | When |
|---|---|---|---|
| Update check | GitHub (`api.github.com`, `github.com`) | A request for the latest release | Automatically at most once a day, which you can turn off in Preferences; or when you choose *Check for Updates*. Never in the Microsoft Store edition, which the Store updates. |
| Update Now | GitHub (`github.com`) | Downloads the new release and its checksums | Only when you choose *Update Now* |
| Plugin catalog | GitHub (`raw.githubusercontent.com`) and the download links the catalog lists | Requests for the list of published plugins and the plugins you install | When you open the *Available* tab of the Plugins window or install a plugin |
| Online component library | 3D CraftHouse (`3dcrafthouse.constructcraft.net`) | Requests for the catalog, thumbnails and the components you choose | When you open or use the library |
| Site location: map | OpenStreetMap (`tile.openstreetmap.org`) | Requests for the map tiles of the area you view | While the Site Location window is open |
| Site location: address search | Nominatim (`nominatim.openstreetmap.org`) | The address you type, or the coordinates of the marked point when you ask for its address, and the interface language | Only when you search or ask for the address |
| Site location: elevation | Open-Meteo (`api.open-meteo.com`) | The coordinates of the marked point | Only when you ask for the elevation |
| Site location: surroundings | Overpass API (`overpass-api.de`) | The bounds of the area to import | Only when you choose *Import Surroundings* |
| Plugins | The hosts each plugin declares | Whatever that plugin requests | Only for plugins that declare the `network` permission, and only to the hosts listed in their manifest |

Privacy policies of these services: [GitHub](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement), [OpenStreetMap Foundation](https://osmfoundation.org/wiki/Privacy_Policy) (map tiles and Nominatim), [Open-Meteo](https://open-meteo.com/en/terms), [Overpass API](https://overpass-api.de/). 3D CraftHouse is part of the ConstructCraft project and follows this policy: it has no accounts or tracking, and its web server may keep standard access logs (IP address, time, requested file) for operation and security.

Plugins are written by third parties. A plugin that uses the network can send data to the hosts it declares; read its description and its source before you install it. In the app, a plugin can use the network only after you turn on its network permission in the Plugins window, where you can also turn it off. The plugin catalog itself is downloaded from GitHub only when you open its *Available* tab or install a plugin.

The command line, the scripts and the MCP server run locally. The MCP server talks only to the program that started it over standard input and output, and opens no network port. When you connect an AI assistant to it, what that assistant sends to its own provider is governed by that provider's policy.

## The website

constructcraft.net is a static site hosted on [GitHub Pages](https://docs.github.com/pages/getting-started-with-github-pages/about-github-pages#data-collection). It sets no cookies and has no analytics, advertising or tracking scripts.

- GitHub, which hosts the site, receives your IP address and request details to serve the pages and protect them, under GitHub's privacy statement.
- The pages load fonts from [Google Fonts](https://developers.google.com/fonts/faq/privacy), so Google receives your IP address when it serves them.
- Links to GitHub, Discord, the Microsoft Store and other sites take you to those services, under their own policies.

## Microsoft Store

If you install ConstructCraft from the Microsoft Store, Microsoft handles the purchase, download, installation and updates, and may collect data under the [Microsoft Privacy Statement](https://privacy.microsoft.com/privacystatement). We receive only the aggregate reports Partner Center gives every publisher (such as install counts and crash summaries), which do not identify you.

## Children

ConstructCraft does not collect personal data from anyone, including children.

## Your rights

Since we do not collect or store personal data about you, there is nothing for us to access, correct or delete. For data held by the services above, contact them directly. If you have a question about this policy, or you believe the app sends something it should not, open an issue on [GitHub](https://github.com/francisreboucas/constructcraft/issues) or write to francisreboucas@gmail.com.

## Changes

If a new version of the app starts contacting a new service, this page will be updated before that version is released, and the date at the top will change. The history of this page is public in the repository.
