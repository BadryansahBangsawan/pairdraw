---
title: Photos
description: Fill a layer with a free stock photo from Unsplash or Pexels in Pairdraw.
---

# Photos

Pairdraw searches the free photo libraries of [Unsplash](https://unsplash.com) and [Pexels](https://www.pexels.com) from a layer's image fill. Both let anyone use their photos for free, and both ask for an API key to search them, which is free too. The key stays on your device.

Searching and using photos needs a network connection to the service you search.

## Filling a Layer with a Photo

Draw the frame or shape the photo should fill, then:

1. Open its fill and switch it to **Image**.
2. Choose **Stock photo** in the preview.
3. Before you type, the picker shows the service's own picks: Unsplash's editorial feed or Pexels' curated photos. Type what you're looking for, such as `mountains` or `coffee`; more results load as you scroll. Hover over a photo, or move to it with the arrow keys, to see who took it.
4. Pick one. It becomes the layer's image fill and keeps the fill's scale mode, so **Fill**, **Fit**, **Crop**, and **Tile** work on it as on any image.

The service button in the picker's header switches between Unsplash and Pexels. The picker opens on the one you used last, or on one with a key when that one has none. Until a service has a key, the picker says so: choose **Open Settings**, paste the key for the service under **Free stock photos** in **Settings → Images**, and choose **Test and save**, which tries the key with one request to the service first.

An Unsplash app has two keys: paste its **Access Key**, not its Secret key. A new Unsplash app allows 50 requests an hour until Unsplash approves it for production; each search, each page of results, and each test counts.

Pexels has paused issuing new API keys. If you already have a Pexels key, it still works; otherwise use Unsplash.

## Generating Images with AI

With your own key for OpenAI or an OpenAI-compatible service, set up under **Create and edit images** in **Settings → Images**, you can generate images from a prompt. A generation becomes a new layer, or fills the image fill you are editing. The same page holds the key for removing or replacing an image layer's background — with your AI image service or with remove.bg — from the canvas menu's **AI image** group or the command search. **Convert image to vector** there sets up the service that traces an image into paths. Removing a background and replacing it with a scene you describe each undo in one step.

## Credits and Keys

Unsplash and Pexels ask that photos are credited to the people who took them; the picker names the photographer of each photo. Pairdraw tells Unsplash when one of its photos is used, as its API terms require.

Change or remove the keys in **Settings → Images**. Agents that search photos through Pairdraw use the same keys, unless **Use paid image services** is turned off for them in **Settings → AI assistants**.
