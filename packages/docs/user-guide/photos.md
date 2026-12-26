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
3. Before you type, the picker shows the service's own picks: Unsplash's editorial feed or Pexels' curated photos. Type what you're looking for, such as `mountains` or `coffee`; **Show more** loads further results.
4. Pick one. It becomes the layer's image fill and keeps the fill's scale mode, so **Fill**, **Fit**, **Crop**, and **Tile** work on it as on any image.

The service menu in the picker's header switches between Unsplash and Pexels. The picker opens on the one you used last, or on one with a key when that one has none. Until a service has a key, the picker says so: choose **Open Settings**, open the service under **Free stock photos** in **Settings → Images**, paste your key, and save it. A saved key is replaced with **Test and save**, which tries the new key against the service first.

An Unsplash app has two keys: paste its **Access Key**, not its Secret key.

## Generating Images with AI

With your own key for OpenAI or an OpenAI-compatible service, set up in **Settings → Images**, you can generate images from a prompt. A generation becomes a new layer, or fills the image fill you are editing. **Settings → Images** also holds the key for removing or replacing an image layer's background — with your AI image service or with remove.bg — from the canvas menu's **AI image** group, the image fill picker, or **Search or run** (<kbd>⌘</kbd><kbd>K</kbd>). Removing a background and replacing it with a scene you describe each undo in one step.

## Credits and Keys

Unsplash and Pexels ask that photos are credited to the people who took them. Pairdraw tells Unsplash when one of its photos is used, as its API terms require.

Change or remove the keys in **Settings → Images**. A coding agent's stock photo action uses the same keys.
