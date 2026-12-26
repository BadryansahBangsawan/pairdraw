# Port map: rust-rewrite

167 of 1221 units have a Rust port; no original changed since it was recorded.

## Ports

| Unit | Crate | In Rust | Kept in the original | Cases | Last diff | Original | Last change |
| --- | --- | --- | --- | ---: | ---: | --- | --- |
| `packages/core/src/canvas/` | `rust/canvas-root-rs` | `needsIsolatedBlendLayer`, `isHardwareRenderer`, `isSoftwareRenderer`, `computeHandleVisibleVertices`, `separatedBadgeCenters`, `rulerEdgeLabel`, `rulerLabel`, `normalizeDashPattern` | `figmaBlendModeToSkia`, `setPaintBlendMode`, `canMakeBooleanSourcePath`, `canMakeBooleanSourceNode`, `makeFlattenPath`, `baseShapePath`, `nodeHasVisibleFill`, `nodeHasVisibleStroke`, `strokeAreaPath`, `canContainFlattenableChildren`, `makeBooleanSourcePath`, `placedPath`, `windingRuleOf`, `makeBooleanOperationPath`, `booleanResultBounds`, `groupFitOptions`, `paintBooleanOperation`, `renderBooleanOperation`, `rendererName`, `hasFloatRenderTarget`, `supportsFloatRenderTarget`, `getCachedDropShadow`, `getCachedBlur`, `getCachedDecalBlur`, `getCachedMaskBlur`, `applyClippedBlur`, `hasReducibleEffects`, `renderNoiseEffects`, `paintFills`, `drawVectorMultiStyleFills`, `drawNodeFill`, `applyFill`, `patternTileLayout`, `applyMeshFill`, `applyGradientFill`, `applyImageFill`, `flattenLayerToVectorProps`, `flattenNodesToVectorProps`, `ensureFlashPaint`, `nodeScreenBox`, `drawNodeHighlightRect`, `layoutGridsVisible`, `drawLayoutGrids`, `renderMaskedChildIds`, `drawNodeEditOverlay`, `canOutlineStroke`, `outlineStrokeLayer`, `layersToOutline`, `drawPencilOverlay`, `drawPenOverlay`, `drawRegionHatch`, `SkiaRenderer`, `drawRulers`, `drawRulerBadge`, `rulerStep`, `renderChildIds`, `renderNodeSelf`, `renderNode`, `renderSection`, `renderComponentSet`, `renderShape`, `renderShapeUncached`, `paintShapeContent`, `renderText`, `isolatesInnerShadows`, `renderEffects`, `renderLayerShadows`, `nodeHasRadius`, `nodeHasSmoothCorners`, `makeSmoothRRectPath`, `withNodeOutline`, `drawOutline`, `makeNodeShapePath`, `makePolygonPath`, `makeShapeWithTextDetailsPath`, `makeRRect`, `makeRRectWithSpread`, `clipNodeShape`, `getVectorPaths`, `getFillGeometry`, `getStrokeGeometry`, `makeArcPath`, `getStrokeCapEntity`, `getStrokeJoinEntity`, `drawDashedRRectWithSolidCorners`, `arrowHeadPath`, `drawArrowHeads`, `applyStrokeShader`, `setStrokeBlendMode`, `configureStrokePaint`, `drawStyledRRectStroke`, `drawNodeStroke`, `drawStrokeWithAlign`, `drawRRectStrokeWithAlign`, `strokeNodeShape`, `textureDisplacementTile`, `textureEffectOf`, `withTextureEffect` | 1252 | 1252/1252 | unchanged | none |
| `packages/core/src/canvas/guides/` | `rust/canvas-guides-rs` | `distanceToGuideSegment`, `createGuideOverlayState` | `drawGuides`, `getGuideScreenSegment`, `hitTestGuides`, `computeGuideRedline` | 225 | 225/225 | unchanged | none |
| `packages/core/src/canvas/images/` | `rust/canvas-images-rs` | `hasImageAdjustments` | `releaseImageAdjustments`, `adjustedImageShader`, `createImageCache`, `ImagePreviewCache`, `needsImagePreviews`, `previewEdge`, `landsOnOutputPixels`, `drawOffOutputGrid`, `makeImageShader` | 205 | 205/205 | unchanged | none |
| `packages/core/src/canvas/labels/` | `rust/canvas-labels-rs` | `canvasLabelForeground`, `labelViewport`, `hitTestStatusLabels`, `statusDotCenter`, `statusDotHitRect` | `LabelCache`, `drawSectionTitles`, `drawComponentLabels`, `drawFrameTitles`, `hasFrameTitle`, `pillLayout`, `labelLayout`, `LabelParagraphCache`, `measureGlyphWidth`, `drawSingleSelectionSize`, `drawSelectionLabels`, `placeStatusLabel`, `sectionStatusPill`, `drawSectionStatus`, `drawStatusDot`, `sectionLabelColors`, `frameTitleColor`, `measureLabel`, `labelHitOptions`, `measureLabelText`, `ellipsizeLabelText`, `labelTransform`, `frameLabelPlacement`, `labelScreenMatrix`, `labelLocalPoint` | 1081 | 1081/1081 | unchanged | none |
| `packages/core/src/canvas/noise/` | `rust/canvas-noise-rs` | `noiseContrast`, `noiseCell`, `noiseTileInputs`, `noiseUniformValues`, `noiseLevelShares`, `noiseMeanLevel`, `cellValue` | `noiseGrainEffect`, `releaseNoiseGrainEffect`, `renderFigmaNoiseEffects`, `packNoiseUniforms`, `noiseLevelTile`, `noiseColorTile` | 936 | 936/936 | unchanged | none |
| `packages/core/src/canvas/overlays/` | `rust/canvas-overlays-rs` | `computeMeasurementSegments`, `pixelGridVisible`, `nextFocus`, `focusOutlines`, `edgePoint`, `spacingGuideLabel` | `annotationMarker`, `measurementLine`, `drawAnnotationOverlays`, `autoLayoutSpacingBands`, `drawAutoLayoutSpacing`, `drawAutoLayoutHover`, `drawComponentSetBorders`, `drawConnectorHover`, `drawConnectorSelection`, `drawConnectorTarget`, `drawSnapGuides`, `drawSnapMarks`, `drawMarquee`, `drawFlashes`, `drawLayoutInsertIndicator`, `drawDropTarget`, `drawEditingText`, `drawGradientHandles`, `drawImageCrop`, `strokeLayoutOutlines`, `strokeLayoutChildren`, `drawLayoutOutlines`, `measurementParentId`, `drawPill`, `drawMeasurementSegment`, `drawMeasurements`, `withScreenStroke`, `inNodeSpace`, `outlineNode`, `polyline`, `drawPixelGrid`, `drawPresenceCursors`, `prototypeConnections`, `drawPrototypeConnections`, `drawHoverHighlight`, `drawCodeFocus`, `drawSelection`, `drawNodeSelection`, `drawNodeOutline`, `drawGroupBounds`, `getRotatedCorners`, `drawHandle`, `drawShapeHandles`, `drawSlotOutlines`, `guideScreenLine`, `drawSpacingGuide`, `textCaretColor`, `drawTextEditOverlay` | 1253 | 1253/1253 | unchanged | none |
| `packages/core/src/canvas/renderer/` | `rust/canvas-renderer-rs` | `effectRasterScale`, `effectRasterScaleMatches`, `canCacheEffectRaster` | `rendererNow`, `skColorSpace`, `documentImageInfo`, `drawnColor`, `resolveFillColorInfo`, `resolveFillColor`, `resolveFillColorInDocumentSpace`, `resolveStrokeColorInfo`, `resolveStrokeColor`, `boundPaintKey`, `documentSurfaceFor`, `presentDocumentSurface`, `releaseDocumentSurface`, `EffectRasterCache`, `waitForFonts`, `settleFontWaiters`, `resolveLabelFontCoverage`, `syncFontGeneration`, `trackFontDemand`, `isTextPictureCurrent`, `getFontProvider`, `loadFonts`, `prepareForExport`, `releaseLiveImages`, `destroyRenderer`, `installRendererDomainMethods`, `drawLabelPass`, `drawOverlayPass`, `drawChromePass`, `initializeRendererPaints`, `initializeSelectionPaintColors`, `withWorldViewport`, `recordNodePicture`, `recordWorldPicture`, `renderSceneToCanvas`, `renderFromEditorState`, `render`, `playSceneGraph`, `computeRetainedSubtreeBounds`, `renderSceneBacking`, `invalidateScenePicture`, `clearSubtreePictureCache`, `getNodePicturePaintKey`, `setNodePicturePaintKey`, `deleteNodePicturePaintKey`, `clearNodePicturePaintKeys`, `invalidateAllPictures`, `invalidateNodePicture`, `flashNode`, `aiMarkActive`, `aiMarkDone`, `aiFlashDone`, `aiEnter`, `aiClearAll`, `hasActiveFlashes`, `hasTransientPreviews`, `renderPageWithPreviews`, `mapVisualBounds`, `worldNodeVisualBounds`, `subtreeVisualBounds` | 480 | 480/480 | unchanged | none |
| `packages/core/src/canvas/renderer/retained-backing/` | `rust/canvas-retained-backing-rs` | `clamp`, `smoothAverage` | `updateSceneBackingPreviewState` | 432 | 432/432 | unchanged | none |
| `packages/core/src/canvas/shaders/` | `rust/canvas-shaders-rs` | `translateShader` | `boundUniformValues`, `packShaderUniforms`, `shaderSamplers`, `compileShader`, `drawUserShaderFill`, `drawShaderEffectChain`, `drawShaderEffectLayer`, `makeSdfImage`, `sdfShader` | 236 | 236/236 | unchanged | none |
| `packages/core/src/canvas/shadows/` | `rust/canvas-shadows-rs` | `strokeGrowsOutline`, `paintCastsShadow`, `strokeOutset` | `castsFromOwnShape`, `castsOwnShapeDropShadow`, `regularStrokeOutline`, `drawShapeDropShadow`, `drawOutlineDropShadow`, `drawRingDropShadow`, `clipOutShapeKnockout`, `drawShapeInnerShadow`, `isLayerContainer`, `fillsCastShadow`, `paintsCastShadow`, `hasDrawnChildren`, `drawSilhouette`, `paintsOverKnockout`, `silhouetteBounds`, `shadowIncludesChildren`, `separateShadowChildren` | 610 | 610/610 | unchanged | none |
| `packages/core/src/canvas/strokes/` | `rust/canvas-strokes-rs` | `strokeAlignShare`, `fittedDashPattern` | `lineStrokePath`, `drawLineStroke`, `makeLineStrokeOutline`, `drawOutlinedDashes`, `strokeSideWeights`, `sideStrokeRRects`, `drawIndividualSideStrokes`, `sideDashSpans`, `strokeDashesByOutline`, `drawDashedRectStroke` | 226 | 226/226 | unchanged | none |
| `packages/core/src/canvas/text/` | `rust/canvas-text-rs` | `snapDerivedGlyphBaseline`, `drawnFontVariations`, `paragraphSourceFamilies`, `resolveParagraphFontFamilies`, `savedGlyphInk`, `laidOutText`, `utf8Length` | `hasDecoration`, `textDecorationRects`, `savedDecoratedGlyphs`, `laidOutDecoratedGlyphs`, `drawTextDecorations`, `savedTextDecorationRects`, `drawTextLayout`, `createDerivedGlyphPathCache`, `createGlyphSilhouetteCache`, `hasRotatedDerivedGlyphs`, `isReflowedPathText`, `applyGlyphTransform`, `drawReflowedPathTextSilhouettes`, `canDrawSavedText`, `drawsSavedText`, `drawDerivedText`, `drawnFontAxes`, `loadedFace`, `nodeFontReadiness`, `isNodeFontLoaded`, `measureTextNode`, `buildTextPicture`, `outlineInk`, `keycapFrame`, `drawKeycapFrame`, `appendOutlineCommand`, `textGlyphPaths`, `textNodeToOutlinePath`, `pushParagraphStyle`, `characterFace`, `characterFamily`, `laidOutGlyphs`, `connectorLabelPlaceholderNode`, `stickyPlaceholderNode`, `shapeText`, `withTextShaper`, `withFigExportRuntime`, `utf16IndicesByUtf8` | 1323 | 1323/1323 | unchanged | none |
| `packages/core/src/canvas/text/layout/` | `rust/canvas-text-layout-rs` | `allSame` | `buildParagraph`, `TextLayout`, `figmaLineBox`, `shapedLinesByLine`, `placeLines` | 205 | 205/205 | unchanged | none |
| `packages/core/src/design-memory/` | `rust/core-design-memory-rs` | `isColor` | `designViolations`, `checkDesignEdit`, `checkDesignValues`, `describeDesignMemory`, `distilDesignValues`, `proposesValue`, `currentDesignRules`, `createDesignGuard`, `DesignMemoryRefusalError`, `describeDesignViolation`, `describeDesignWarnings`, `variableValues`, `styleValues`, `isStyleNode`, `resolveDesignRules`, `nearestColor`, `nearestNumber`, `designValues`, `designValueKey`, `copiedValueKey` | 29 | 29/29 | unchanged | none |
| `packages/core/src/editor/` | `rust/core-editor-rs` | `scenePixelColor`, `opacityFromBuffer` | `createAlignmentActions`, `ReadOnlyLibraryDefinitionError`, `getNodeEditCapability`, `assertNodeEditable`, `duplicateNode`, `createClipboardActions`, `createColorSpaceActions`, `syncComponentsHolding`, `syncEditedComponents`, `createComponentSyncScheduler`, `createComponentActions`, `createEditor`, `createDesignMemoryActions`, `createDesignTokenActions`, `documentColors`, `createDocumentGraph`, `createDocumentSettingsActions`, `sampleScenePixels`, `sampleSceneColor`, `eyedropperChanges`, `applySampledColor`, `createFigCompressionActions`, `createFontActions`, `editedGradient`, `editedGradientLayout`, `rendererInvalidationForChanges`, `createGraphEventSubscription`, `createGraphReadActions`, `createGuideActions`, `createIconActions`, `loadBoundIcons`, `editableImageFillIndex`, `imageEditCrops`, `imageCropTransform`, `editedImage`, `editedImageLayout`, `imageEditChanges`, `hasEditableImage`, `createImageEditActions`, `createDesignIssueActions`, `createLayoutModeActions`, `createLineEndActions`, `createNodePreviewActions`, `createNodeActions`, `createNudgeActions`, `createPageViewportStore`, `componentSetsUsed`, `createPageActions`, `createRenderRequests`, `createSelectionActions`, `createShapeActions`, `createStatusActions`, `createStickyActions`, `createStructureActions`, `createStyleNode`, `supportsStyleKind`, `createStyleActions`, `createTextActions`, `pushCreatedSubtreesUndo`, `createUndoActions`, `createVariableBindingActions`, `createVariableActions`, `createVariationActions`, `createVectorizeActions`, `visibleCanvas`, `createViewportActions` | 527 | 527/527 | unchanged | none |
| `packages/core/src/editor/alignment/` | `rust/core-alignment-rs` | `tidyPositions`, `packPositions` | `createArrangeActions`, `createFlipRotateActions` | 751 | 751/751 | unchanged | none |
| `packages/core/src/editor/clipboard/` | `rust/core-clipboard-rs` | `addsRenamed`, `clipboardImportHasDependencies`, `clipboardImportHasConflicts` | `createClipboardAssetActions`, `createCodePasteActions`, `matchClipboardComponents`, `matchClipboardCollections`, `matchClipboardStyles`, `planClipboardImport`, `createClipboardCopyActions`, `importClipboardDependenciesWithUndo`, `importClipboardDependencies`, `resolvedClipboardBindings`, `detachClipboardNode`, `applyExistingStyles`, `createClipboardExportActions`, `createClipboardFontActions`, `recreateSnapshots`, `deleteIds`, `restoreDeletedEntries`, `clipboardPlacement`, `translateOnCanvas`, `createClipboardPlacementActions`, `captureClipboardSnapshot`, `createStyledPasteActions`, `captureClipboardVariables`, `importClipboardVariables`, `remapClipboardVariableBindings` | 781 | 781/781 | unchanged | none |
| `packages/core/src/editor/connectors/` | `rust/core-connectors-rs` | `magnetAt` | `connectorAttachment`, `createConnectorDrawActions`, `createConnectorEndpointActions`, `fitEmptyLabelToPlaceholder`, `createConnectorLineActions`, `createConnectorRouting`, `createConnectorStyleActions` | 265 | 265/265 | unchanged | none |
| `packages/core/src/editor/history/` | `rust/core-history-rs` | `diffFields`, `writeRecord` | `executeAtomicTool`, `captureNode`, `recordDocumentChange`, `captureDocumentChange`, `touchedTopLevelIds`, `isEmptyDocumentChange`, `applyDocumentChange`, `restoreDocumentChange`, `withOpenEditsPaused`, `recordEdit`, `recordEditAsync`, `collectNodePositions`, `pushPositionUndo`, `commitPositionChange`, `captureSources`, `restoreSources`, `collectSubtrees`, `snapshotSubtree`, `restoreSubtree` | 599 | 599/599 | unchanged | none |
| `packages/core/src/editor/scale/` | `rust/core-scale-rs` | `scaleAroundPoint`, `scaleFactorForSize`, `parseScaleFactor` | `createScaleActions`, `isScaleAnchor`, `scaleAnchorFraction`, `scaleAnchorPoint`, `scaledBounds`, `rescaleRoots`, `rescaleBounds`, `captureRescale`, `rescaleChanges`, `rescaleNodes` | 676 | 676/676 | unchanged | none |
| `packages/core/src/editor/views/` | `rust/core-editor-views-rs` | `presentationViewport` | `createCanvasViewActions`, `currentPlace`, `returnToPlace`, `createPresentationActions`, `resolveEditorProfile`, `offeredTool`, `findShaderModeTarget`, `createShaderModeActions` | 316 | 316/316 | unchanged | none |
| `packages/core/src/figma-api/` | `rust/core-figma-api-rs` | `firstTextureOnly`, `parseFigmaEffects`, `tryParseFigmaEffects`, `invalidSetterValue`, `finiteNumber`, `finiteOrNull`, `layoutGrowChoice`, `dashPatternValues`, `finiteTransform`, `overrideRecordedKeys`, `isOverrideMarkerField`, `parseFigmaPaints`, `mergeSlotSettings`, `figmaSlotSettings`, `withFigmaRotation`, `withOrigin` | `nodeId`, `graph`, `raw`, `strokeOwner`, `assertProxyEditable`, `prepareFollowedFieldEdit`, `fitGroupsAround`, `hostFitOptions`, `updateNode`, `editNode`, `assertComponentSourceScope`, `exposeInstanceSwap`, `installComponentPropertyAccessors`, `componentFromNode`, `installDevStatusAccessors`, `issuePath`, `toFigmaEffect`, `flattenSceneNodes`, `freshRead`, `freshReadGraph`, `registerFreshGraph`, `underlyingGraph`, `ImageTooLargeError`, `storeImage`, `createImage`, `imageByHash`, `readBoundedImage`, `fetchImage`, `FigmaAPI`, `instanceOverrides`, `canPushInstanceOverrides`, `pushInstanceOverrides`, `resetInstanceOverrideFields`, `resetInstanceOverrides`, `installInstanceOverrideAccessors`, `getPageBackgrounds`, `getPageColor`, `hasStoredBackground`, `setDefaultPageBackground`, `setPageBackgrounds`, `toFigmaPaint`, `startPendingLayout`, `flushPendingLayout`, `flushPendingLayoutBefore`, `startPendingComponentSync`, `flushPendingComponentSync`, `isPairdrawPluginData`, `getPluginData`, `setPluginData`, `getPluginDataKeys`, `getSharedPluginData`, `setSharedPluginData`, `getSharedPluginDataKeys`, `installPluginDataMethods`, `FigmaNodeProxy`, `setPageHost`, `loadPage`, `pageOfNode`, `toFigmaReaction`, `parseFigmaReactions`, `computeAbsoluteRenderBounds`, `nodeProxyToJSON`, `shapeDetailFields`, `newShapeWithText`, `installShapeWithTextAccessors`, `assertSlotSettings`, `prepareSlotMove`, `prepareSlotInsertion`, `prepareNodeClone`, `prepareSlotRemoval`, `installSlotAccessors`, `setStrokeWeight`, `setStrokeAlign`, `setDashPattern`, `setIndependentStrokeWeight`, `containerTransform`, `setContainerTransform`, `findAll`, `findOne`, `findChild`, `findChildren`, `findAllWithCriteria`, `combineComponentsAsVariants`, `switchVariant`, `addVariantAxis`, `editVariantAxis`, `variantPropertiesOf`, `syncVariantName` | 3788 | 3788/3788 | unchanged | none |
| `packages/core/src/figma-api/accessors/text/` | `rust/core-figma-accessors-text-rs` | `invalid`, `received`, `numberProblem` | `hyperlinkTarget`, `installTextNodeProxyAccessors`, `openTypeFeaturesPatch`, `fontNameStyle`, `installTextRangeMethods`, `installTextReferenceMethods` | 520 | 520/520 | unchanged | none |
| `packages/core/src/figma-api/text/` | `rust/core-figma-text-rs` | `lineHeightValue`, `letterSpacingValue`, `spacingProblem` | `rangeSharedStylePatch`, `assertTextBindableField`, `rangeBindingChanges`, `getRangeBoundVariable`, `styleRunsForCharacters`, `insertCharacters`, `deleteCharacters`, `getRangeListOptions`, `setRangeListOptions`, `getRangeIndentation`, `setRangeIndentation`, `getRangeParagraphSpacing`, `setRangeParagraphSpacing`, `getParagraphSpacing`, `paragraphStylesForCharacters`, `assertTextRange`, `getRangeTextStyle`, `getTextStyle`, `getStyledTextSegments`, `rangeHasUnderline` | 136 | 136/136 | unchanged | none |
| `packages/core/src/figma-api/variables/` | `rust/core-figma-variables-rs` | `variableAlias` | `isTextBindableField`, `assertBindableField`, `bindingVariable`, `hasBindableField`, `setLayerBinding`, `setEmptyTextBinding`, `paintBindings`, `setPaintBindings`, `figmaBoundVariables`, `FigmaVariablesAPI`, `figmaVariableValue`, `storedVariableValue`, `FigmaVariable`, `FigmaVariableCollection`, `assertVariableName`, `writeVariableValue` | 235 | 235/235 | unchanged | none |
| `packages/core/src/geometry/` | `rust/core-geometry-rs` | `panelNumber`, `figmaRotation`, `gradientHandles`, `gradientStopPoint`, `gradientStopPosition`, `moveGradientHandle`, `hitTestGradientHandles`, `imageTransformFromLocalMatrix`, `imageCropQuad`, `coveringImageBounds`, `croppedImageTransform`, `pannedImageTransform`, `scaledImageTransform`, `resizedCropRect`, `imageCropHandles`, `quadContains`, `hitTestImageCrop`, `imageCropHitDirection`, `draggedLineEnds`, `viewportMatrix`, `hasTransformHandles`, `transformZoneAt`, `pressesTinyLayer` | `connectorScreenEnds`, `connectorRouteHandles`, `connectorScreenLabel`, `panelPosition`, `panelRotation`, `panelPositionChange`, `panelRotationChange`, `gradientHandleLayout`, `imageCropLayout`, `isLineLike`, `lineEndPoints`, `lineWorldEnds`, `aimLine`, `projectedNode`, `nodeOrientationMatrix`, `nodeScreenBounds`, `createSceneGeometry`, `selectionPath`, `selectionHandleRect`, `rotationHandleLayout` | 10002 | 10002/10002 | unchanged | none |
| `packages/core/src/geometry/handles/` | `rust/core-geometry-handles-rs` | `isWholeArc`, `arcFieldValue`, `arcWithField`, `hitTestShapeHandles`, `isArcHandle`, `isRadiusHandle` | `arcOf`, `arcHandles`, `unitOffset`, `arcAtPoint`, `arcHandleValue`, `arcChanges`, `hasShapeHandles`, `cornerRadii`, `cornerRadiusOf`, `dragsSingleCorner`, `shapeHandleLayout`, `shapeHandleValue`, `pointCountAtPoint`, `starRatioAtPoint`, `cornerRadiusAtPoint`, `cornerRadiusChanges` | 908 | 908/908 | unchanged | none |
| `packages/core/src/icons/` | `rust/core-icons-rs` | `createPathStroke`, `parseIconName`, `extractPathsFromElements`, `extractSVGContent`, `isSVGPathShown`, `extractPaths`, `scalePathInfos`, `buildIconData` | `createIconifyAPIClient`, `createIconProvider`, `pathStrokeLineStyle`, `createIconifyProvider`, `placeIcon`, `drawIcon`, `detachIcon`, `iconColor`, `recolorIcon`, `swapIcon`, `createIconSetsProvider` | 5157 | 4941/4941 | unchanged | none |
| `packages/core/src/icons/svg/` | `rust/core-icons-svg-rs` | `presentationVisible`, `opacityValue`, `normalizeSVGPaint` | `isElement`, `inlineStyles`, `presentationFor`, `num`, `combinedTransform`, `elementLayer`, `collectTextPieces`, `textInfo` | 683 | 683/683 | unchanged | none |
| `packages/core/src/io/formats/code/` | `rust/core-code-rs` | `detectCodeText`, `codeStylesheet` | `detectCode`, `readCodeDocument` | 526 | 526/526 | unchanged | none |
| `packages/core/src/io/formats/design-tokens/` | `rust/core-design-tokens-rs` | `referencePath`, `decodeColor`, `decodeFontWeight`, `decodeFontFamily`, `variableTypeOf`, `tokenPath`, `pathName`, `fileSegment`, `tokenTree`, `tokenReference`, `confinedDesignSystemPath`, `documentTokens`, `readDesignTokens`, `isShadow`, `shadowTokenValue`, `withOriginalName`, `designTokenIssueMessage`, `trimNumber`, `colorTokenValue`, `dimensionTokenValue` | `applyTokenImport`, `styleNodeProps`, `styleNodeType`, `importTokensIntoGraph`, `decodeDimension`, `decodeVariableToken`, `exportDesignTokens`, `placeTokens`, `designSystemStylesheets`, `readDesignSystemStylesheet`, `importDesignSystemFiles`, `typographyValue`, `styleTokens`, `variableTokenType`, `literalTokenValue` | 4160 | 4160/4160 | unchanged | none |
| `packages/core/src/io/formats/design-tokens/css/` | `rust/core-design-tokens-css-rs` | `namesFont`, `formatCSSColor` | `knownTokens`, `readCSSDesignTokens`, `patchTokenStylesheet`, `syncTokenStylesheet`, `readCSSTokenValue`, `sameCSSTokenValue`, `rewriteCSSTokenValue` | 678 | 641/641 | unchanged | none |
| `packages/core/src/io/formats/design-tokens/sync/` | `rust/core-token-sync-rs` | `driftNeedsChoice` | `syncedTokenSources`, `syncTokensIntoGraph`, `tokenSourceForFiles`, `syncTokenFiles`, `tokenValueSignature`, `planTokenSync`, `trackTokenDrift`, `tokenSnapshot`, `readTokenSourceFiles` | 213 | 213/213 | unchanged | none |
| `packages/core/src/io/formats/drawio/` | `rust/core-drawio-rs` | `labelPositionOf`, `dashOf`, `lineColor`, `shapeName`, `labelFormat` | `createEdge`, `bindEdge`, `keptEdge`, `sceneGraphToDrawIO`, `drawioToSceneGraph`, `readLabel`, `labelTextHTML`, `shapePaint`, `paintOpacity`, `labelFields`, `round`, `placed`, `placedValues`, `isDrawioCellNode`, `endpointPagePoint`, `placedEndpoint`, `vertexKind`, `drawioShapeValues`, `drawioWriteWarnings`, `drawioWriteWarningText` | 1220 | 1220/1220 | unchanged | none |
| `packages/core/src/io/formats/fig/export/` | `rust/core-fig-export-rs` | `encodeFigFilePayload` | `exportFigFile`, `compressFigData`, `firstUnclaimedLocalId`, `layerSourceGuids`, `collectComponentPropertyIds`, `exportSchema`, `prepareFigExport`, `figExportRecordOptions`, `figFileExtras`, `assignVariableGuid`, `assignVariableGuids`, `assignSharedStyleGuids`, `sequentialPositions`, `appendVariableNodeChanges` | 203 | 203/203 | unchanged | none |
| `packages/core/src/io/formats/html/` | `rust/core-html-rs` | `htmlClassNames`, `htmlElementCount` | `readHTMLDocument`, `headlessHTMLStyler`, `renderNodesToHTML`, `sceneGraphFromStyledHTML`, `sceneGraphFromStyledHTMLAsync`, `vectorElement` | 511 | 511/511 | unchanged | none |
| `packages/core/src/io/formats/raster/` | `rust/core-raster-rs` | `exportRenderScale` | `hasAdjustedImagePaints`, `bakeAdjustedImages`, `comparePNGs`, `initCanvasKit`, `headlessRenderer`, `headlessRenderNodes`, `headlessRenderThumbnail`, `createCanvasKitRasterCodec`, `renderRegionToImage`, `assertExportSize`, `computeContentBounds`, `prepareSelectionRenderGraph`, `selectionRenderGraph`, `renderNodesToImage`, `thumbnailFrame`, `renderThumbnail`, `sliceRegion`, `drawRegionToImage` | 222 | 222/222 | unchanged | none |
| `packages/core/src/io/formats/svg/` | `rust/core-svg-rs` | `formatColor`, `formatSolidColor`, `solidFillOpacity`, `noiseDensityTable`, `parseSVGViewBox`, `parseSVGSize`, `svgRootId`, `isSVGMarkup`, `renderSVGNode`, `round`, `geometryBlobToSVGPath` | `openPathElements`, `arrowHeadElements`, `vectorArrowHeads`, `nextDefId`, `resolveFill`, `parseSVGDocument`, `parseSVGFragment`, `createFilterDef`, `renderRegionSVG`, `renderNodesToSVG`, `renderNodeSVGElement`, `FilterBuilder`, `floodColor`, `noiseFilter`, `textureFilter`, `prepareSVGImport`, `createSVGNodesFromImport`, `createSVGNodes`, `svg`, `roundedPolygonPath`, `makePolygonPoints`, `roundedRectPath`, `arcPath`, `svgPathSink`, `boxOutlinePath`, `nodeOutlinePath`, `shapeWithTextOutlinePath`, `shapeWithTextDetailsPath`, `alignedStroke`, `alignedStrokeElement`, `shapeWithTextDetailElements` | 4049 | 4049/4049 | unchanged | none |
| `packages/core/src/layout/` | `rust/core-layout-rs` | `hitAutoLayoutHandle`, `autoLayoutDragValue` | `restoredHuggedSize`, `applyYogaLayout`, `measureAutoLayoutHandles`, `autoLayoutDragChanges`, `asLaidOutIn`, `asFlatLeaf`, `heldHugAxis`, `fillKeepsSizeInHuggingParent`, `ownAxisSizing`, `setMainAxisSizing`, `setCrossAxisSizing`, `markFlowChanged`, `keepsSavedLayout`, `usesDetachedDerivedLayout`, `keepsSavedFrameSize`, `applyEffectiveGeneratedTextLayout`, `primaryAxisGap`, `siblingOverlap`, `setFlexFlow`, `insertFlowBox`, `laidOutFlowBox`, `setFlowEdges`, `gridTracksForAxis`, `createGridChildNode`, `gridChildBox`, `buildGridTree`, `createLayoutRunner`, `shapeWithTextFit`, `shapeWithTextWidthFor`, `fitShapeWithTextFrame`, `applyContentInsets`, `contentInsetsSize`, `applyStrokeMargins`, `strokeRoom`, `hasTextAutoResizeChange`, `textAutoResizeChanges`, `sizeAutoResizingText`, `estimateTextSize`, `autoWidthWrapWidth`, `getTextMeasurer`, `setTextMeasurer`, `measureTextForLayout`, `measureAutoWidthText`, `installTextMeasurer`, `withTextMeasurer`, `reconcileVariableLayouts`, `liveYogaNodeCount`, `yogaNodeCreationCount`, `createYogaNode`, `configureAbsoluteChild`, `configureNonTextLeaf`, `applyLockedAspectRatio`, `applyMinMaxConstraints`, `mapGridTrack`, `freeYogaTree`, `mapJustify`, `mapAlign`, `mapAlignSelf`, `parentStretchedAxis` | 3313 | 3313/3313 | unchanged | none |
| `packages/core/src/library/` | `rust/core-library-rs` | `canonicalJSONString`, `contentHash`, `isValidLibraryId`, `isValidLibraryAssetKey`, `libraryAssetIdentityKey`, `decodeStoredLibraryValue`, `libraryUpdateImpact` | `publishableLibraryRoots`, `existingAssetKey`, `ensureLibraryAssetKeys`, `duplicateLibraryAssetKeys`, `remapCopiedReferences`, `findLibraryDefinition`, `diffLibraryManifests`, `assertLibraryId`, `assertLibraryAssetKey`, `libraryAssetKeyForComponent`, `planOutdatedLibraryInstances`, `libraryDependencyRoots`, `copyLibraryTree`, `materializeLibraryAsset`, `createLibraryUpdatePreview`, `MemoryLibraryCatalog`, `createLibraryRevision`, `discoverPublishableLibraryChanges`, `createSelectiveLibraryRevision`, `serializeLibraryRevision`, `encodeStoredLibraryRevision`, `deserializeLibraryRevision`, `extractLibrarySnapshot`, `canonicalLibraryNode`, `describeSnapshotAssets`, `readSourceLibraryPublication`, `writeSourceLibraryPublication`, `summarizeLibraryUpdate`, `planLibraryInstanceUpdates`, `LibraryRevisionIntegrityError`, `LibraryRevisionNotFoundError`, `isLibraryRevisionIntegrityError`, `isLibraryRevisionNotFoundError`, `validateLibraryRevision` | 2034 | 2034/2034 | unchanged | none |
| `packages/core/src/lint/` | `rust/core-lint-rs` | `safeFixes`, `isDefaultName`, `nameWords`, `isMultipleOf`, `getNodePath`, `ownsComponentTree`, `inComponentTree` | `graphFixTarget`, `applyLintFixes`, `Linter`, `createLinter`, `defineRule`, `nearestValue` | 1622 | 1622/1622 | unchanged | none |
| `packages/core/src/profiler/frame/` | `rust/core-profiler-frame-rs` | `toSpeedscopeJSON` | `CaptureStack`, `FrameStats` | 235 | 235/235 | unchanged | none |
| `packages/core/src/prototype/` | `rust/core-prototype-rs` | `easingAt`, `easingCSS`, `pathChanges`, `pointerLeftTrigger`, `sameReaction`, `primaryAction`, `startSession`, `shownFrame`, `restartSession`, `transitionMs`, `animationFor`, `dissolveEasing`, `sessionDrawKey`, `runCorePrototypeScript` | `framesOnPage`, `playHitTest`, `pointerPath`, `hasPointerTriggers`, `pointerReactions`, `revertFor`, `effectiveReactions`, `reactionsWithInherited`, `componentLayer`, `componentLayerResolver`, `withoutInheritedCopies`, `asInstanceEdit`, `changeTarget`, `createPlayScene`, `createPlayScenes`, `scrollsInPlay`, `scrollRange`, `scrollAlong`, `clampScroll`, `scrollIntoView`, `scrollShiftX`, `scrollShiftY`, `liftedChildIds`, `startFrame`, `topFrameOf`, `reactionAt`, `step`, `timeoutReactions`, `snapshotPlayFrame`, `TimelineError`, `planTimeline`, `frameAt`, `evaluateVariable` | 6186 | 6186/6186 | unchanged | none |
| `packages/core/src/text/` | `rust/core-text-rs` | `transformTextCase`, `textHasFallbackScript`, `emojiText`, `mayHoldEmoji`, `fallbackDrawsCharacter`, `isTraditionalOnlyHan`, `fontFallbackScriptForCharacter`, `cjkFallbackScriptForLanguage`, `cjkLocalFallbackFamilies`, `fontFallbackManifest`, `nextGraphemeBoundary`, `previousGraphemeBoundary`, `normalizeLinkURL`, `isOpenableLinkURL` | `textCaseSegments`, `shownTextSlice`, `shownText`, `shownCharacters`, `nodeStyle`, `characterStyles`, `styleRunsWithPatch`, `textStyleChanges`, `layerTextStyleChanges`, `mixedTextStyleKeys`, `shownTextStyle`, `textNeedsFallbackScript`, `textFallbackScriptsWithoutCoverage`, `textNeededFallbackScripts`, `TextEditor`, `canDrawPlatformEmoji`, `savedEmojiCharacters`, `fontFallbackEntry`, `hyperlinkSpans`, `hyperlinkSpanAt`, `hyperlinkInRange`, `styleRunsWithHyperlink`, `getTextOutlineSupport`, `textNodeToOutlineLayout`, `resolveFontReadiness`, `listDocumentFonts`, `replaceDocumentFonts`, `getStyleAt`, `applyStyleToRange`, `removeStyleFromRange`, `selectionHasStyle`, `insertedStyleAt`, `insertRunsWithStyle`, `adjustRunsForDelete`, `runsAfterTyping`, `toggleBoldInRange`, `toggleItalicInRange`, `toggleDecorationInRange` | 5268 | 5268/5268 | unchanged | none |
| `packages/core/src/text/font/` | `rust/core-text-font-rs` | `isDocumentFontFileName`, `facesFromStyles`, `standardFace`, `standardFaces`, `hasFamilyFace`, `nearestFamilyFace`, `fontFaceFromFigmaFontName`, `fontFaceRenderFamily`, `fontWeightMatchOrder`, `chooseLocalFontMatch`, `findLocalFont` | `createFontFaceBatch`, `BundledFonts`, `FamilyFaceCatalog`, `makeParagraphBuilder`, `resetFontCollection`, `documentFontsOf`, `registerDocumentFonts`, `prepareDocumentFonts`, `mergeArchiveFonts`, `documentFontData`, `browserFaceDescriptors`, `fontFeatureTags`, `shardCovers`, `glyphIndex`, `hasGlyphOutlines`, `measureTextWithFont`, `fontDecorationMetricsSync`, `fontVerticalMetricsSync`, `fontGlyphCoverageSync`, `fontHasGlyphSync`, `getGlyphOutlineMetricsSync`, `shapedAdvancesSync`, `glyphOutlineSourceSync`, `shardOutlineSources`, `glyphAdvanceSync`, `probeGlyphOutlineCommands`, `isHarfBuzzLoaded`, `loadHarfBuzz`, `setHarfBuzzSubsetLocator`, `loadHarfBuzzSubsetter`, `harfBuzzFont`, `fontInstance`, `glyphCommands`, `shapeText`, `fontInstanceVariations`, `staticFontInstance`, `LocalFonts`, `FontManager`, `faceStyleName`, `textStyleName`, `faceForStyle`, `textFaceName`, `collectNamedNodeFontFaces`, `leaseFontProvider`, `readFontReadiness`, `SharedReads`, `sameFontFile`, `withHarfBuzz`, `UnsupportedFontFormatError`, `fontTableView`, `isVariableFont`, `hasTrueTypeOutlines`, `fontAxes`, `hasNamedInstance`, `namedInstances`, `namedInstanceVariations`, `sfntFontName`, `sfntFamilyNames`, `isWOFF2`, `sfntFont` | 2069 | 2069/2069 | unchanged | none |
| `packages/core/src/text/path/` | `rust/core-text-path-rs` | `pathTextIndexAt`, `pathTextSelectionQuads`, `fitTextPathBoxToGlyphs`, `calibratePathTextLayout`, `layoutPathTextFromAdvances`, `reflowPathTextGlyphs`, `pointAtArc`, `nearestArcPoint`, `textPathStartDistance`, `textPathStartArc` | `pathTextCaret`, `getTextPathData`, `sampleTextPath` | 5029 | 5029/5029 | unchanged | none |
| `packages/core/src/text/resolver/` | `rust/core-text-resolver-rs` | `fontFaceDemand`, `fontRemoteCoverageDemand` | `missingGlyphsByScript`, `missingGlyphOccurrences`, `missingGlyphCharacters`, `missingGlyphScripts`, `fontCoverageDemand`, `FontResolver` | 545 | 545/545 | unchanged | none |
| `packages/core/src/text/web-font/` | `rust/core-web-font-rs` | `normalizedCoverageText`, `webFontSubsetsForText` | `exportWebFontFaceAssets`, `createProviderUnifont`, `isRemoteFontSource`, `WebFontResolver` | 1126 | 1046/1046 | unchanged | none |
| `packages/core/src/tools/` | `rust/core-tools-rs` | `buildDebugLog`, `nodeNotFound`, `parseToolColor`, `parseOptionalToolColor` | `toolsToAI`, `registerComponentCatalog`, `getComponentCatalog`, `registerHTMLToolHost`, `getHTMLToolHost`, `NodeNotFoundError`, `defineTool`, `parseToolArgs`, `toolChangesDocument`, `isToolExposed`, `isAtomicTool`, `requireNode`, `requireNodes`, `toolFailure`, `getRawNodeOrError`, `nodeToResult`, `nodeSummary`, `nodeTraversalInput`, `toolNumber`, `nodeIdsField`, `textRangeError`, `registerVideoEncoder`, `getVideoEncoder` | 1118 | 1118/1118 | unchanged | none |
| `packages/core/src/tools/analyze/` | `rust/core-analyze-rs` | `calcClusterConfidence` | - | 220 | 220/220 | unchanged | none |
| `packages/core/src/tools/analyze/diff/` | `rust/core-diff-rs` | `formatOperations`, `parseOperations`, `jsxPatch` | `planOperations`, `applyOperations`, `diffDocuments`, `diffPageLayersJSX`, `deltaOperations`, `projectTree`, `diffProjections` | 953 | 953/953 | unchanged | none |
| `packages/core/src/tools/analyze/eval/` | `rust/core-eval-rs` | `wrapEvalCode` | `compileScript` | 388 | 388/388 | unchanged | none |
| `packages/core/src/tools/analyze/overlaps/` | `rust/core-overlaps-rs` | `parseNodeTypes`, `matchesParentOverflowScope`, `scoredSeverity`, `passesThresholds`, `parseOverlapScope`, `parseOverlapCategories`, `parseOverlapSeverity` | `visualBoundsArea`, `boundsToRect`, `toNodeSummary`, `isEffectivelyHidden`, `isEffectivelyLocked`, `findPageId`, `findPageIdByName`, `pairRelationship`, `matchesScope`, `filterNodes`, `computeNodeBounds`, `buildParentOverflowResult`, `buildSiblingOverlapResult`, `computeOverlaps` | 2383 | 2383/2383 | unchanged | none |
| `packages/core/src/tools/analyze/responsive/` | `rust/core-responsive-rs` | `widthVariants` | `layoutFrameAtWidth` | 42 | 42/42 | unchanged | none |
| `packages/core/src/tools/css/` | `rust/core-tools-css-rs` | `parseLengthShorthand` | `gradientFillFromCSS`, `lengthShorthandInput` | 245 | 245/245 | unchanged | none |
| `packages/core/src/tools/image-ai/` | `rust/core-image-ai-rs` | `layerNameFromPrompt`, `imageFill` | `canHoldImageFill`, `orientationFor`, `swapLayerImage`, `placeBesideSiblings`, `registerImageAIService`, `getImageAIService` | 509 | 509/509 | unchanged | none |
| `packages/core/src/tools/read/` | `rust/core-tools-read-rs` | `rectsOverlap` | `findEmptySpace`, `childBoxes`, `spaceBesideContent` | 227 | 227/227 | unchanged | none |
| `packages/core/src/tools/stock-photo/` | `rust/core-stock-photo-rs` | `parsePhotoRequests` | `applyPhoto`, `registerStockPhotoProvider`, `setActiveStockPhotoProvider`, `getStockPhotoProviders`, `getActiveProvider`, `setPexelsAPIKey`, `setUnsplashAccessKey`, `getStockPhotoProvider`, `checkStockPhotoKey` | 244 | 244/244 | unchanged | none |
| `packages/core/src/tools/vector/` | `rust/core-tools-vector-rs` | `boundedRasterScale`, `parseVectorNetworkJSON` | `registerImageVectorizer`, `getImageVectorizer` | 724 | 724/724 | unchanged | none |
| `packages/core/src/vector/` | `rust/core-vector-rs` | `bendSegment`, `splitSegmentAt`, `removeVertex`, `deleteVertex`, `mirrorHandle`, `findOppositeHandle`, `findAllHandles`, `fitCircleArc`, `isClosedThinCrescent`, `findConnectedComponents`, `extractSubNetwork`, `isOpenVectorNetwork`, `evalCubic`, `splitCubicAt`, `segmentToAbsolute`, `isLineSegment`, `cubicExtrema`, `computeAccurateBounds`, `nearestPointOnCubic`, `nearestPointOnNetwork`, `cutAtVertex`, `breakAtVertex`, `cutSegmentAt`, `joinEndpoints`, `straightenSegment`, `isSmoothVertex`, `toggleVertexSmooth`, `regenerateFillGeometry`, `simplifyFreehand`, `freehandNetwork`, `vectorHandleId`, `vectorHandleParts`, `findChainStart`, `buildChains`, `strokeRuns`, `transformBoxPoints`, `vectorPointsBox`, `boxCorners`, `rotationAbout`, `rotateBoxMatrix`, `rebaseVectorNetwork`, `regionAtPoint`, `regionVertexIndices`, `regionHatchPeriod`, `remapRegions`, `reindexRegionLoops`, `transformVectorPoints`, `scalesBox`, `scaleBoxMatrix`, `deleteVectorParts`, `duplicateVectorParts` | `vectorNetworkToCenterlinePath`, `vectorNetworkToPath`, `geometryBlobToPath`, `addSegmentDirected`, `addLoopToPath`, `addOpenSegmentsToPath`, `addStrokeRunToPath`, `vectorChangesFromPagePath`, `selectedVectorPoints` | 10514 | 10395/10395 | unchanged | none |
| `packages/core/src/vector/vectorize/svg/` | `rust/core-vectorize-svg-rs` | `parseSVGGradients`, `resolveSVGViewportMapping`, `transformSVGPoint` | `resolveGradientFill`, `svgToVectorPaths`, `mapSVGPathToViewport`, `mapSVGPointToViewport`, `applySVGTransformToPath` | 1078 | 1078/1078 | unchanged | none |
| `packages/design-jsx/src/behaviours/` | `rust/design-jsx-behaviours-rs` | `containerPart`, `namesComponent` | - | 426 | 426/426 | unchanged | none |
| `packages/design-jsx/src/connectors.ts` | `rust/design-jsx-connectors-rs` | `connectorRefDeclarations` | - | 211 | 211/211 | unchanged | none |
| `packages/design-jsx/src/definitions.ts` | `rust/design-jsx-definitions-rs` | `designJSXPropertyNames`, `designJSXProp` | - | 604 | 604/604 | unchanged | none |
| `packages/design-jsx/src/effects.ts` | `rust/design-jsx-effects-rs` | `dropShadow`, `innerShadow`, `layerBlur`, `backgroundBlur`, `foregroundBlur`, `noise`, `texture` | - | 1100 | 1100/1100 | unchanged | none |
| `packages/design-jsx/src/elements.ts` | `rust/design-jsx-elements-rs` | `elementNodeType`, `elementTag`, `elementBindings`, `elementProps`, `elementPropsByName`, `elementSchema`, `elementOwnLayer` | - | 1344 | 1344/1344 | unchanged | none |
| `packages/design-jsx/src/overrides/` | `rust/design-jsx-overrides-rs` | `isColor`, `isFillValue`, `fillFromValue`, `isStrokeValue`, `textLengthProp`, `textLengthJSX` | - | 452 | 452/452 | unchanged | none |
| `packages/design-jsx/src/paints.ts` | `rust/design-jsx-paints-rs` | `isShaderFill`, `solid`, `linearGradient`, `radialGradient`, `angularGradient`, `diamondGradient`, `gradient` | - | 1644 | 1644/1644 | unchanged | none |
| `packages/design-jsx/src/props-overrides.ts` | `rust/design-jsx-props-overrides-rs` | `normalizeStyleProps` | - | 234 | 234/234 | unchanged | none |
| `packages/design-jsx/src/streaming/` | `rust/design-jsx-streaming-rs` | `readLiteral` | `createStreamingJSXParser`, `projectPreview` | 748 | 611/611 | unchanged | none |
| `packages/design-jsx/src/text-content.ts` | `rust/design-jsx-text-content-rs` | `isTextContent` | - | 281 | 281/281 | unchanged | none |
| `packages/design-jsx/src/tree.ts` | `rust/design-jsx-tree-rs` | `plainTextOf`, `isTreeNode` | - | 500 | 500/500 | unchanged | none |
| `packages/design-jsx/src/variables/` | `rust/design-jsx-variables-rs` | `scalarProps`, `paintProps` | - | 31 | 31/31 | unchanged | none |
| `packages/dom-css/src/behaviours/` | `rust/dom-css-behaviours-rs` | `booleanOf`, `controlRoles`, `groupOf` | - | 727 | 727/727 | unchanged | none |
| `packages/dom-css/src/behaviours/states/` | `rust/dom-css-states-rs` | `conditionSelector`, `cssName`, `propAttribute` | - | 783 | 783/783 | unchanged | none |
| `packages/dom-css/src/export/components/react/` | `rust/dom-css-react-rs` | `PRIMITIVE`, `defaultOf`, `moduleClass`, `numeric`, `classValue`, `NUMBER_STATE`, `reactImport` | - | 1772 | 1581/1581 | unchanged | none |
| `packages/dom-css/src/runtime/css/` | `rust/css-rs` | `closingParen`, `decodedCSS`, `mentionsURL`, `mentionsResource`, `isLocalResource`, `resourcesAreLocal`, `splitDeclarations`, `withoutResourceDeclarations`, `withoutResourceRules` | - | 2219 | 2041/2041 | unchanged | none |
| `packages/dom-css/src/tokens/` | `rust/dom-css-tokens-rs` | `parseFeatureCondition`, `featureConditionCSS`, `modeConditionName`, `readCustomProperties`, `modeConditionKey`, `cssValueTokens`, `cssTokenProperty`, `tokenSlug`, `parseCSSName`, `cssNameCodeSyntax`, `cssNameVariableName`, `defaultModeAttributeName`, `modeAttribute`, `defaultModeCondition`, `parseWithBrowser` | - | 3581 | 3581/3581 | unchanged | none |
| `packages/drawio/src/embedded.ts` | `rust/embedded-rs` | `isDrawIOExportFileName` | - | 231 | 231/231 | unchanged | none |
| `packages/drawio/src/inflate.ts` | `rust/inflate-rs` | `inflateBudget`, `boundedInflate`, `percentDecoded` | - | 825 | 825/825 | unchanged | none |
| `packages/drawio/src/read.ts` | `rust/read-rs` | `parseDrawIOFile` | - | 511 | 511/511 | unchanged | none |
| `packages/drawio/src/style.ts` | `rust/style-rs` | `parseStyle`, `formatStyle`, `styleNumber`, `styleFlag` | - | 977 | 977/977 | unchanged | none |
| `packages/emit/src/estree.ts` | `rust/estree-rs` | `isNode`, `child`, `children`, `identifier`, `string`, `number`, `isIdentifierName`, `object`, `array`, `member`, `json`, `call`, `stringUnionType`, `objectType`, `fill`, `printModule`, `printExpression`, `parseModule`, `parseExpression`, `parseType` | - | 3850 | 3699/3699 | unchanged | none |
| `packages/emit/src/jsx.ts` | `rust/emit-jsx-rs` | `identifier`, `literal`, `container`, `whitespace`, `stringValue`, `spread`, `attribute`, `text`, `inlineText`, `element`, `fragment`, `printJSX`, `printModule` | - | 2850 | 2850/2850 | unchanged | none |
| `packages/emit/src/vue.ts` | `rust/emit-vue-rs` | `attribute`, `bound`, `model`, `renderIf`, `spread`, `element`, `text`, `interpolation`, `printTemplate`, `componentElements`, `printComponent` | - | 2363 | 2363/2363 | unchanged | none |
| `packages/fig/src/archive.ts` | `rust/fig-archive-rs` | `figArchiveMetaJSON`, `parseFigBuffer`, `readFigArchiveParts`, `renameFigArchive`, `writeFigArchive`, `compressFigDataSync`, `readFigArchiveMeta` | - | 285 | 284/284 | unchanged | none |
| `packages/fig/src/clipboard/encode.ts` | `rust/fig-clipboard-encode` | `encodeFigmaClipboard` | - | 38 | 38/38 | unchanged | none |
| `packages/fig/src/clipboard/import.ts` | `rust/fig-clipboard-import-rs` | `figmaClipboardPayload`, `figmaNodesBounds` | - | 648 | 623/623 | unchanged | none |
| `packages/fig/src/document/component/` | `rust/fig-component-rs` | `slotContentDependencies` | - | 606 | 408/408 | unchanged | none |
| `packages/fig/src/document/fragment.ts` | `rust/fig-fragment-rs` | `normalizeFigFragment` | - | 265 | 233/233 | unchanged | none |
| `packages/fig/src/document/variables.ts` | `rust/fig-document-variables-rs` | `isModeledVariableType` | - | 34 | 34/34 | unchanged | none |
| `packages/fig/src/fonts.ts` | `rust/fig-fonts-rs` | `figFontsManifest`, `resolveFigFonts` | - | 662 | 626/626 | unchanged | none |
| `packages/fig/src/index.ts` | `rust/fig-container` | `readFigContainer`, `writeFigContainer` | - | 73 | 70/70 | unchanged | none |
| `packages/fig/src/instance-overrides/bindings/properties.ts` | `rust/fig-binding-properties-rs` | `instanceBindings`, `componentBindings` | - | 481 | 451/451 | unchanged | none |
| `packages/fig/src/instance-overrides/source-index.ts` | `rust/fig-source-index-rs` | `idOf`, `parentIdOf`, `indexRecords`, `bySavedPosition`, `isActiveRecord`, `sameGuid`, `readOverrideKey`, `recordMatches` | - | 10786 | 10680/10680 | unchanged | none |
| `packages/fig/src/node-change/annotations.ts` | `rust/fig-annotations-rs` | `annotationFromChange`, `annotationToChange`, `measurementFromChange`, `categoryFromChange`, `categoryToChange` | - | 1098 | 1050/1050 | unchanged | none |
| `packages/fig/src/node-change/derived-text/` | `rust/fig-derived-text-rs` | `emojiGlyphFields`, `convertFigmaDerivedTextGlyphs` | - | 615 | 524/524 | unchanged | none |
| `packages/fig/src/node-change/export/context.ts` | `rust/fig-export-context-rs` | `parseGuidOrNull` | - | 309 | 278/278 | unchanged | none |
| `packages/fig/src/node-change/export/override-claims.ts` | `rust/fig-override-claims-rs` | `mergeOverrides` | - | 241 | 221/221 | unchanged | none |
| `packages/fig/src/node-change/export/slots.ts` | `rust/fig-export-slots-rs` | `slotDefinitionFields` | - | 223 | 212/212 | unchanged | none |
| `packages/fig/src/node-change/font/` | `rust/fig-font-rs` | `convertFontFeatures`, `applyFontFeaturesToKiwi`, `standardStyleNamer`, `savedFace`, `figmaAxisTagToString`, `stringToFigmaAxisTag`, `convertFontVariations` | - | 8075 | 7834/7834 | unchanged | none |
| `packages/fig/src/node-change/generated/` | `rust/fig-generated-rs` | `sublayerRecord`, `generatedSlotPath`, `generationOverridesOf`, `derivedFrameEntriesOf` | - | 2101 | 2069/2069 | unchanged | none |
| `packages/fig/src/node-change/images.ts` | `rust/fig-images-rs` | `nameImagesForFigma`, `figImageEntries` | - | 454 | 428/428 | unchanged | none |
| `packages/fig/src/node-change/paint.ts` | `rust/fig-paint-rs` | `safeColor`, `fillToKiwiPaint`, `convertStrokeAlign`, `modeledEffectType`, `modeledEffectIndexes` | - | 1068 | 1057/1057 | unchanged | none |
| `packages/fig/src/node-change/path/` | `rust/fig-path-rs` | `encodePathCommandsBlob`, `bakeGlyphScale` | - | 1925 | 1201/1201 | unchanged | none |
| `packages/fig/src/node-change/plugin-data.ts` | `rust/fig-plugin-data-rs` | `applyTextPathBoxPluginData`, `extractTextPathBox`, `extractMeshFills`, `remapEffectBindings`, `remapEffectBindingsToRaw`, `extractBoundVariables`, `extractPluginData`, `extractPluginRelaunchData`, `mergePluginData`, `serializePluginRelaunchData` | - | 2061 | 2030/2030 | unchanged | none |
| `packages/fig/src/node-change/style/` | `rust/fig-style-rs` | `styleRefId`, `importHyperlink` | - | 95 | 95/95 | unchanged | none |
| `packages/fig/src/node-change/text/` | `rust/fig-text-rs` | `importParagraphStyles`, `mapTextDecoration`, `isFigmaAutoLineHeight`, `convertLineHeight`, `convertLetterSpacing`, `figmaLineHeight`, `figmaLetterSpacing` | - | 5949 | 5870/5870 | unchanged | none |
| `packages/fig/src/node-change/variable/` | `rust/fig-variable-rs` | `referencesVariable`, `variableConsumptionEntries`, `mergeVariableConsumptionMaps`, `resolveVariableConsumptionEntry`, `sourceVariableBindingScales`, `numericVariableAssignmentScales`, `numericVariableBindingScales`, `linearVariableExpression`, `pluginDataNodeChange`, `withoutTokenPluginData`, `readModeConditions`, `readModeAttribute`, `modeAttributePluginData`, `unsupportedExpressionData` | - | 29046 | 28751/28751 | unchanged | none |
| `packages/fig/src/node-change/vector/` | `rust/fig-vector-rs` | `toKiwiWindingRule`, `fromKiwiWindingRule`, `alignGeometryWindingRules`, `resolveVectorNetwork`, `resolveStyleOverrideFills`, `resolveVectorStyleOverrideFills`, `resolveGeometryPaths`, `decodeVectorNetworkBlob`, `buildStyleOverrideTable`, `encodeVectorNetworkBlob`, `textPathStartSegment` | - | 2175 | 1884/1884 | unchanged | none |
| `packages/fig/src/node-classification.ts` | `rust/node-classification-rs` | `isUnsupportedFigFragmentType`, `isFigClipboardVisualType` | - | 474 | 474/474 | unchanged | none |
| `packages/fig/src/record-patch/record-pages.ts` | `rust/fig-record-pages-rs` | `nearestOfType`, `recordsById`, `figRecordPages` | - | 765 | 719/719 | unchanged | none |
| `packages/fig/src/record-patch/slot-content.ts` | `rust/fig-slot-content-rs` | `assignedSlotContentIds` | - | 226 | 214/214 | unchanged | none |
| `packages/fig/src/source-metadata.ts` | `rust/fig-source-metadata-rs` | `staleFigmaRawFields`, `effectiveFigmaRawNodeFields`, `effectiveFigmaSourcePayload`, `readEffectiveFigmaRawField` | - | 133 | 133/133 | unchanged | none |
| `packages/fig/src/source-metadata.ts` | `rust/source-metadata-rs` | `staleFigmaRawFields` | - | 302 | 302/302 | unchanged | none |
| `packages/fig/src/thumbnail.ts` | `rust/thumbnail-rs` | `isPNG` | - | 287 | 287/287 | unchanged | none |
| `packages/fig/src/zip.ts` | `rust/fig-zip-rs` | `readVerifiedArchive` | - | 52 | 52/52 | unchanged | none |
| `packages/kiwi/src/fig/` | `rust/fig-rs` | `getSchemaBytes`, `isCodecReady`, `compress`, `decompress`, `encodeMessage`, `decodeMessage`, `peekMessageType`, `createNodeChangesMessage`, `createNodeChange`, `defaultFigDataCompressor`, `parseFigKiwiChunks`, `decompressFigKiwiData`, `decompressFigKiwiDataAsync`, `isUnsetGuid`, `guidToString`, `stringToGuid`, `parseVarint`, `isKiwiMessage`, `getKiwiMessageType`, `isZstdCompressed`, `hasFigWireHeader`, `skipFigWireHeader`, `buildMultiplayerURL`, `parseVariableId` | - | 4510 | 4426/4426 | unchanged | none |
| `packages/kiwi/src/schema-runtime/` | `rust/schema-runtime-rs` | `encodeBinarySchema`, `parseSchema`, `quote`, `findDefinition`, `findField`, `validateSchema`, `expectFieldNumber`, `expectEnumValue` | - | 1918 | 1912/1912 | unchanged | none |
| `packages/pen/src/annotations.ts` | `rust/pen-annotations-rs` | `isAnnotation` | - | 44 | 44/44 | unchanged | none |
| `packages/pen/src/assets.ts` | `rust/assets-rs` | `iconName`, `iconOptions`, `isDocumentAssetPath`, `isDataURL`, `parseImportedImageURL` | - | 1346 | 1346/1346 | unchanged | none |
| `packages/pen/src/geometry.ts` | `rust/geometry-rs` | `pathNetwork`, `lineNetwork`, `networkToSVGPath` | - | 839 | 839/839 | unchanged | none |
| `packages/pen/src/images.ts` | `rust/images-rs` | `penCropTransform` | - | 224 | 224/224 | unchanged | none |
| `packages/pen/src/jsonc.ts` | `rust/jsonc-rs` | `stripJSONComments` | - | 440 | 440/440 | unchanged | none |
| `packages/pen/src/layout.ts` | `rust/layout-rs` | `mapLayoutMode`, `mapJustifyContent`, `mapAlignItems` | - | 1513 | 1513/1513 | unchanged | none |
| `packages/pen/src/paints.ts` | `rust/paints-rs` | `mapBlendMode`, `strokeFields` | - | 1466 | 1466/1466 | unchanged | none |
| `packages/pen/src/placeholders.ts` | `rust/placeholders-rs` | `isPlaceholder`, `placeholderLabel` | - | 2090 | 2090/2090 | unchanged | none |
| `packages/pen/src/placement.ts` | `rust/placement-rs` | `isPlain` | - | 384 | 384/384 | unchanged | none |
| `packages/pen/src/plugin-data.ts` | `rust/plugin-data-rs` | `unresolvedRef` | - | 259 | 259/259 | unchanged | none |
| `packages/pen/src/variables.ts` | `rust/variables-rs` | `isVarRef` | - | 86 | 86/86 | unchanged | none |
| `packages/pen/src/write.ts` | `rust/pen-write-rs` | `penWriteWarningText` | - | 217 | 217/217 | unchanged | none |
| `packages/scene-graph/src/ancestor-turn.ts` | `rust/ancestor-turn-rs` | `degToRad`, `rotatePoint`, `isTurned`, `transformLocalPoint`, `unturnedTopLeft`, `childrenTurn`, `turnedLocalPoint`, `transformedLocalBounds` | - | 7525 | 7525/7525 | unchanged | none |
| `packages/scene-graph/src/arrow-caps.ts` | `rust/arrow-caps-rs` | `isArrowCap`, `arrowCapOverflow`, `collectArrowEndpoints`, `equilateralArrowPoints`, `arrowLinesSegments`, `triangleCapPoints`, `diamondCapPoints`, `circleCapRadius`, `hasTrimmedShaft`, `trimArrowShafts`, `lineStrokeEnds` | - | 2928 | 2928/2928 | unchanged | none |
| `packages/scene-graph/src/asset-keys.ts` | `rust/asset-keys-rs` | `derivedAssetKey`, `derivedAssetVersion` | - | 422 | 422/422 | unchanged | none |
| `packages/scene-graph/src/behaviours/` | `rust/sg-behaviours-rs` | `isNumberRange`, `guessOnOff`, `booleanBinding`, `numberSettings` | - | 847 | 847/847 | unchanged | none |
| `packages/scene-graph/src/clipping.ts` | `rust/sg-clipping-rs` | `clipPolygon`, `clipBoundsToPolygon` | - | 564 | 564/564 | unchanged | none |
| `packages/scene-graph/src/color/` | `rust/sg-color-rs` | `compositeOver`, `contrastRatio`, `darkenForContrast`, `readableForeground`, `tryParseColor`, `parseColor`, `colorToHex`, `colorToHex8`, `colorToHexRaw`, `colorToRgba255`, `colorToCSS`, `colorToCSSCompact`, `colorToDocumentCSS`, `colorToPreviewCSS`, `rgba255ToColor`, `colorToFill`, `colorDistance`, `resolveOkHCLForPreview`, `parseDisplayableColor`, `resolveRGBAForPreview`, `colorToDisplayCSS`, `getDefaultRenderColorSpace`, `normalizeColor`, `okhclToRGBA`, `rgbaToOkHCL`, `serializeOkHCLPayload`, `parseOkHCLPayload`, `fitsGamut`, `convertColor`, `colorToProfileCSS`, `linearSRGBMatrix`, `toExtendedSRGB` | - | 8173 | 8173/8173 | unchanged | none |
| `packages/scene-graph/src/comments/` | `rust/sg-comments-rs` | `withLiveComments`, `commentThreadNumbers`, `mergeCommentThreads`, `hasNewerComments`, `byCreatedAt`, `liveReplies`, `takesPartInThread`, `findLiveCommentThread`, `replyToCommentThread`, `resolveCommentThread`, `deleteCommentThread`, `deleteCommentReply`, `commentTimestamp`, `createCommentReply` | - | 2726 | 2726/2726 | unchanged | none |
| `packages/scene-graph/src/connectors/` | `rust/sg-connectors-rs` | `controlledElbowRoute`, `controlledCurveRoute`, `elbowControlPoints`, `elbowJoints`, `dragElbowSegment`, `curveControlPoints`, `curveMidpoint`, `dragCurve`, `simplify`, `elbowRoute`, `connectorEndGap`, `connectorLabelPositionAt`, `placeConnectorLabel`, `along`, `isStraight`, `straightPieces`, `pieceLength`, `pointAt`, `subPiece`, `exitPoint`, `piecesBounds`, `connectorNetwork`, `routeConnector`, `sideMidpoint`, `opposite`, `sidesFor`, `attachment`, `connectorSides`, `connectorDash`, `connectorStroke`, `freeEndpoint`, `boundEndpoint` | - | 10916 | 10916/10916 | unchanged | none |
| `packages/scene-graph/src/coordinate.ts` | `rust/sg-coordinate-rs` | `isTranslationOnly` | - | 214 | 214/214 | unchanged | none |
| `packages/scene-graph/src/css/` | `rust/sg-css-rs` | `parseCSSBackgroundImages`, `parseCSSGridTracks`, `parseCSSFlexDirection`, `parseCSSJustifyContent`, `parseCSSAlignItems`, `parseCSSAlignSelf`, `parseCSSFontFamily`, `formatCSSFontFamily`, `parseCSSFontFamilies`, `isGenericFontFamily`, `genericFontFamilyClass`, `parseCSSLineHeight`, `parseCSSLetterSpacing`, `parseCSSNumber`, `parseCSSColor`, `splitCSSValue` | - | 3996 | 3897/3897 | unchanged | none |
| `packages/scene-graph/src/effects.ts` | `rust/sg-effects-rs` | `isShadowEffect`, `effectSupportsBinding`, `normalizeEffects` | - | 623 | 623/623 | unchanged | none |
| `packages/scene-graph/src/export-format.ts` | `rust/export-format-rs` | `clampExportQuality`, `isExportFormatId` | - | 49 | 49/49 | unchanged | none |
| `packages/scene-graph/src/export-scale.ts` | `rust/export-scale-rs` | `clampExportScale`, `isValidExportScale` | - | 50 | 50/50 | unchanged | none |
| `packages/scene-graph/src/figjam/` | `rust/sg-figjam-rs` | `figJamFillMode`, `isFigJamTypeface` | - | 222 | 222/222 | unchanged | none |
| `packages/scene-graph/src/font-style.ts` | `rust/font-style-rs` | `parseFontStyle`, `namesWidth`, `styleToWeight`, `normalizeFontFamily`, `faceLoadKey`, `standardStyleName`, `styleSpelling`, `namesWeight`, `faceStyleKey` | - | 1825 | 1825/1825 | unchanged | none |
| `packages/scene-graph/src/generated/` | `rust/sg-generated-rs` | `stickyShadows`, `stickyWidth`, `layerStrokesAndEffects` | - | 60 | 60/60 | unchanged | none |
| `packages/scene-graph/src/geometry.ts` | `rust/sg-geometry-rs` | `radToDeg`, `rotatedCorners`, `rotatedBBox`, `strokeOverflow`, `blurSigma`, `blurRadiusForSigma`, `unionVisualBounds`, `intersectVisualBounds`, `geometryCommandCoordCount`, `geometryBlobBounds`, `geometryBlobPolylines` | - | 4324 | 4324/4324 | unchanged | none |
| `packages/scene-graph/src/gradient.ts` | `rust/sg-gradient-rs` | `meshPointCount`, `isMeshFill`, `defaultMeshPoints`, `isGradientFill`, `gradientTransformRows`, `defaultGradientStops`, `isIdentityGradientTransform`, `invertGradientTransform`, `applyGradientTransform`, `gradientPoint`, `linearGradientTransformFromAxes`, `linearGradientTransform`, `ellipticalGradientTransform` | - | 2476 | 2476/2476 | unchanged | none |
| `packages/scene-graph/src/icons/` | `rust/sg-icons-rs` | `iconLayerName`, `isPlacedIconName`, `isNamedIcon` | - | 458 | 458/458 | unchanged | none |
| `packages/scene-graph/src/images.ts` | `rust/sg-images-rs` | `computeImageHash`, `isSVGFile`, `imageHeader`, `imageMimeType`, `imageSize` | - | 1168 | 1168/1168 | unchanged | none |
| `packages/scene-graph/src/instances/overrides.ts` | `rust/sg-instances-rs` | `bindingOverrideField`, `overriddenBindingField`, `variableModeOverrideField`, `overriddenVariableModeCollection`, `assignmentOverrideField`, `overriddenAssignmentId`, `isLayerReferenceOverride`, `createInstanceOverrideState`, `isEmptyInstanceOverrideState`, `serializeInstanceOverrideState`, `deserializeInstanceOverrideState`, `cloneInstanceOverrideState`, `getInstanceOverride`, `copiedComponentLayerId`, `hasInstanceOverride`, `deleteInstanceOverride` | - | 3291 | 3291/3291 | unchanged | none |
| `packages/scene-graph/src/layout/` | `rust/sg-layout-rs` | `lockedAspectRatioTarget`, `sizeKeepingAspectRatio`, `isAutoGridCount`, `layoutGridCount`, `parseAutoLayoutDirection`, `parsePrimaryAxisAlign`, `parseCounterAxisAlign`, `parseLayoutAlignSelf`, `textAutoResizeFor`, `paddingFromShorthand`, `autoLayoutSizingFields` | - | 2013 | 2013/2013 | unchanged | none |
| `packages/scene-graph/src/mutation-impact.ts` | `rust/sg-mutation-impact-rs` | `createSceneMutationImpact`, `mutationLayoutScopeIds` | - | 215 | 215/215 | unchanged | none |
| `packages/scene-graph/src/node-defaults.ts` | `rust/sg-node-defaults-rs` | `createDefaultSourceMetadata`, `defaultNodeName`, `textLayerName` | - | 471 | 471/471 | unchanged | none |
| `packages/scene-graph/src/order-keys.ts` | `rust/order-keys-rs` | `compareOrderKeys`, `fractionalPosition`, `orderKeyBetween`, `hasOrderKeyBetween` | - | 1758 | 1758/1758 | unchanged | none |
| `packages/scene-graph/src/parse-path.ts` | `rust/sg-parse-path-rs` | `parseSVGPath`, `parseSVGPathData`, `parsePluginVectorPath` | - | 1690 | 1690/1690 | unchanged | none |
| `packages/scene-graph/src/plugin-data/` | `rust/sg-plugin-data-rs` | `isPluginDataEntry`, `hasPluginData`, `withoutPluginData` | - | 685 | 685/685 | unchanged | none |
| `packages/scene-graph/src/resize.ts` | `rust/sg-resize-rs` | `resizedChildRect`, `scaledChildRect`, `scaleVectorNetworkForResize` | - | 824 | 824/824 | unchanged | none |
| `packages/scene-graph/src/shaders/` | `rust/sg-shaders-rs` | `parseShaderUniforms`, `shaderSourceKey`, `shaderFramePixels`, `shaderFrameEncoding` | - | 682 | 682/682 | unchanged | none |
| `packages/scene-graph/src/shape-with-text/` | `rust/sg-shape-with-text-rs` | `databaseCap`, `parallelogramSlant`, `shapeWithTextGeometry` | - | 679 | 679/679 | unchanged | none |
| `packages/scene-graph/src/shared-styles.ts` | `rust/shared-styles-rs` | `sharedStyleTypeForKind` | - | 151 | 151/151 | unchanged | none |
| `packages/scene-graph/src/snap.ts` | `rust/sg-snap-rs` | `computeSpacingSnap`, `computeSpacingGuides` | - | 775 | 775/775 | unchanged | none |
| `packages/scene-graph/src/transfer/` | `rust/sg-transfer-rs` | `requireTransferReference` | - | 284 | 284/284 | unchanged | none |
| `packages/scene-graph/src/variables/` | `rust/sg-variables-rs` | `boundNumberValue`, `listBindingsAfterEdit`, `effectColorBindingTarget`, `effectBindingTarget`, `layoutGridBindingTarget`, `isNumericVariableBindingField`, `paintBindingTarget`, `uniformBindingTarget`, `modesDefaultFirst`, `modesInListedOrder`, `tokenNumberFromUnit`, `tokenNumberInUnit`, `runBindingScale` | - | 2933 | 2933/2933 | unchanged | none |
| `packages/scene-graph/src/variables/formula/` | `rust/sg-formula-rs` | `formulaValueType`, `readFormulaToken`, `formulaTokens`, `formulaTokenName`, `isFormulaOperation`, `isFormulaReference`, `formulaOverloads` | - | 2289 | 2289/2289 | unchanged | none |
| `packages/scene-graph/src/variant-name.ts` | `rust/variant-name-rs` | `parseVariantName`, `buildVariantName` | - | 411 | 411/411 | unchanged | none |
| `packages/scene-graph/src/vector-network.ts` | `rust/vector-network-rs` | `mergeVectorNetworks`, `transformVectorNetwork`, `vectorNetworksEqual`, `cloneVectorNetwork`, `validateVectorNetwork`, `normalizeVectorNetwork`, `vectorNetworkToSVGPaths`, `regionSVGPaths`, `looseSegments`, `vectorNetworkPaths` | - | 1934 | 1934/1934 | unchanged | none |

## Not ported yet

In the order `analyze` suggests.

| Unit | Status | Lines | Exports | Readiness |
| --- | --- | ---: | ---: | ---: |
| `packages/scene-graph/src/group-bounds.ts` | ready | 142 | 6 | 89 |
| `tools/checks/type-shapes/src/files.ts` | ready | 26 | 2 | 100 |
| `tools/checks/test-homes/src/homes.ts` | ready | 66 | 5 | 97 |
| `tools/generate/emoji-metrics/src/cmap.ts` | ready | 94 | 2 | 95 |
| `tools/checks/docs/src/guides.ts` | ready | 48 | 2 | 93 |
| `packages/core/src/canvas/overlays/ai/` | ready | 140 | 4 | 100 |
| `packages/scene-graph/src/naming.ts` | caution | 7 | 1 | 100 |
| `packages/core/src/kiwi/fig/node-change/font/` | caution | 58 | 2 | 93 |
| `packages/pen/src/written-nodes.ts` | caution | 12 | 1 | 100 |
| `tools/ci/policy/src/gate.ts` | ready | 8 | 0 | 100 |
| `tools/generate/tauri-menu/src/generate.ts` | ready | 7 | 0 | 100 |
| `packages/cli/src/input.ts` | ready | 7 | 1 | 97 |
| `packages/scene-graph/src/checkpoint.ts` | caution | 271 | 2 | 86 |
| `packages/scene-graph/src/strokes.ts` | caution | 87 | 4 | 96 |
| `packages/vue/src/controls/selection-layout/` | keep | 110 | 2 | 100 |
| `src/app/editor/layers/` | caution | 32 | 3 | 100 |
| `packages/scene-graph/src/guides.ts` | caution | 38 | 1 | 100 |
| `src/app/editor/shader-clock/` | keep | 116 | 2 | 100 |
| `packages/core/src/canvas/node-edit/` | caution | 53 | 2 | 100 |
| `packages/vue/src/controls/variable-modes/` | ready | 106 | 3 | 100 |
| `src/app/editor/links/` | keep | 88 | 10 | 99 |
| `tools/generate/tauri-menu/src/menu.ts` | caution | 69 | 2 | 99 |
| `extensions/chrome/src/picker.ts` | caution | 118 | 1 | 100 |
| `packages/design-jsx/src/scalar-bindings.ts` | caution | 31 | 1 | 95 |
| `packages/fig/src/document/bindings/` | ready | 176 | 5 | 89 |
| `packages/scene-graph/src/random.ts` | ready | 24 | 3 | 87 |
| `packages/scene-graph/src/token-sources/` | caution | 114 | 3 | 92 |
| `packages/vue/src/controls/node-preview/` | keep | 58 | 1 | 98 |
| `src/app/ai/notes/` | keep | 215 | 5 | 92 |
| `src/app/code/script/sandbox/worker/` | blocked | 91 | 1 | 96 |
| `src/app/collab/tree/` | ready | 235 | 4 | 79 |
| `tools/generate/emoji-metrics/src/sfnt.ts` | ready | 54 | 2 | 91 |
| `packages/core/src/canvas/renderer/chunks/` | caution | 370 | 7 | 88 |
| `packages/fig/src/instance-overrides/scale/` | ready | 135 | 3 | 96 |
| `packages/vue/src/canvas/scale/` | ready | 130 | 6 | 100 |
| `packages/vue/src/controls/constraints/` | keep | 105 | 4 | 100 |
| `packages/vue/src/controls/shared-style/` | keep | 110 | 3 | 100 |
| `packages/vue/src/editor/selection-capabilities/` | keep | 120 | 1 | 100 |
| `packages/vue/src/shared/input/select/` | caution | 270 | 9 | 96 |
| `src/app/automation/` | ready | 197 | 11 | 89 |
| `src/app/collab/shared-tree/` | ready | 403 | 24 | 80 |
| `src/app/editor/pages/` | keep | 103 | 2 | 99 |
| `src/app/editor/pen/` | ready | 122 | 5 | 100 |
| `src/app/shell/wheel/` | caution | 60 | 2 | 96 |
| `packages/design-jsx/src/reconcile.ts` | caution | 108 | 1 | 83 |
| `packages/drawio/src/write.ts` | ready | 91 | 1 | 91 |
| `packages/scene-graph/src/hit-test.ts` | caution | 379 | 7 | 92 |
| `packages/vue/src/canvas/viewport/` | ready | 101 | 6 | 97 |
| `packages/vue/src/document/export/` | keep | 240 | 5 | 100 |
| `packages/vue/src/shared/input/move/` | caution | 419 | 4 | 90 |
| `packages/vue/src/variables/` | keep | 172 | 3 | 100 |
| `src/app/automation/tool-access/settings/` | keep | 111 | 3 | 99 |
| `tools/checks/cloud-off/src/modules.ts` | caution | 28 | 1 | 100 |
| `tools/checks/secret-scan/src/scan.ts` | ready | 25 | 2 | 100 |
| `tools/generate/mermaid-sources/src/generate.ts` | ready | 106 | 0 | 88 |
| `packages/core/src/canvas/text/emoji/` | caution | 177 | 5 | 96 |
| `packages/core/src/clipboard.ts` | caution | 246 | 3 | 83 |
| `packages/core/src/text/requirements/` | caution | 99 | 5 | 82 |
| `packages/core/src/tools/variables/` | ready | 279 | 0 | 99 |
| `packages/pen/src/icons.ts` | caution | 134 | 4 | 97 |
| `packages/pen/src/library.ts` | caution | 128 | 4 | 81 |
| `packages/scene-graph/src/polygon.ts` | caution | 178 | 3 | 96 |
| `packages/vue/src/canvas/transform/` | caution | 184 | 7 | 98 |
| `packages/vue/src/controls/node-props/` | keep | 223 | 5 | 78 |
| `packages/vue/src/controls/stroke/` | keep | 316 | 13 | 93 |
| `packages/vue/src/primitives/Toolbar/` | keep | 130 | 5 | 95 |
| `packages/vue/src/shared/input/resize/` | ready | 256 | 5 | 97 |
| `src/app/demo/` | keep | 85 | 5 | 96 |
| `src/app/editor/selection/` | caution | 90 | 5 | 87 |
| `tools/dev/navigation-benchmark/src/compare.ts` | ready | 91 | 2 | 100 |
| `tools/dev/navigation-benchmark/src/recording.ts` | ready | 50 | 2 | 100 |
| `tools/generate/brand/src/check.ts` | ready | 26 | 1 | 97 |
| `tools/generate/emoji-metrics/src/metrics.ts` | ready | 101 | 1 | 92 |
| `packages/fig/src/node-change/instance/` | caution | 92 | 3 | 91 |
| `packages/scene-graph/src/scaling/` | caution | 265 | 6 | 89 |
| `packages/scene-graph/src/statuses/` | caution | 186 | 10 | 96 |
| `packages/vue/src/canvas/tools/` | keep | 134 | 2 | 99 |
| `packages/vue/src/controls/number-variable-binding/` | ready | 72 | 6 | 100 |
| `packages/web-capture/src/sanitize.ts` | caution | 98 | 2 | 96 |
| `src/app/ai/motion/` | caution | 154 | 2 | 87 |
| `src/app/ai/prompts/settings/` | keep | 79 | 2 | 98 |
| `src/app/goodies/` | caution | 256 | 4 | 98 |
| `src/app/shell/accent/` | keep | 215 | 4 | 95 |
| `src/app/usage/` | caution | 68 | 1 | 100 |
| `tools/dev/navigation-benchmark/src/metrics.ts` | ready | 176 | 2 | 96 |
| `extensions/vscode/src/sidebar/` | keep | 60 | 2 | 100 |
| `packages/core/src/editor/play/` | caution | 109 | 3 | 93 |
| `packages/dom-css/src/index.ts` | ready | 60 | 0 | 100 |
| `packages/fig/src/node-change/instance/linkage/` | caution | 76 | 1 | 97 |
| `packages/harness/src/protocol.ts` | caution | 176 | 1 | 96 |
| `packages/scene-graph/src/fields/` | ready | 169 | 0 | 96 |
| `packages/scene-graph/src/matrix.ts` | ready | 92 | 0 | 87 |
| `packages/scene-graph/src/script/` | ready | 44 | 2 | 95 |
| `packages/vue/src/canvas/guides/` | keep | 205 | 2 | 95 |
| `packages/vue/src/canvas/pen/` | keep | 207 | 4 | 97 |
| `packages/vue/src/controls/property-list/` | keep | 186 | 1 | 98 |
| `packages/vue/src/controls/slots/` | ready | 235 | 4 | 94 |
| `src/app/cloud/integration/off/` | keep | 67 | 13 | 100 |
| `src/app/document/autosave/` | caution | 81 | 1 | 92 |
| `src/app/document/io/write/` | caution | 109 | 1 | 97 |
| `src/app/editor/images/` | ready | 74 | 4 | 97 |
| `tools/generate/visual-oracles/src/commands/` | ready | 64 | 1 | 100 |
| `packages/cloud/src/runtime/site/` | caution | 73 | 1 | 95 |
| `packages/cloud/src/server/worker/` | caution | 56 | 2 | 93 |
| `packages/core/src/kiwi/fig/parse/` | caution | 121 | 4 | 85 |
| `packages/dom-css/src/browser.ts` | caution | 125 | 8 | 94 |
| `packages/drawio/src/xml.ts` | caution | 32 | 3 | 95 |
| `packages/scene-graph/src/agent-notes/` | ready | 52 | 4 | 100 |
| `packages/vue/src/canvas/drop/` | keep | 94 | 4 | 93 |
| `packages/vue/src/canvas/vector-input/` | keep | 259 | 6 | 90 |
| `packages/vue/src/canvas/zoom/` | ready | 59 | 2 | 100 |
| `packages/vue/src/controls/appearance/` | keep | 436 | 4 | 84 |
| `packages/vue/src/controls/number-expression/` | ready | 135 | 4 | 86 |
| `src/app/ai/chat/run-location/` | keep | 54 | 2 | 100 |
| `src/app/ai/chat/usage/` | keep | 151 | 9 | 91 |
| `src/app/automation/mcp/clients/settings/` | keep | 68 | 2 | 97 |
| `src/app/editor/panes/` | keep | 278 | 13 | 94 |
| `src/app/editor/scale/` | keep | 55 | 2 | 100 |
| `src/app/editor/shader-mode/` | keep | 153 | 4 | 94 |
| `src/app/settings/validation/` | keep | 70 | 5 | 86 |
| `src/app/shell/commands/` | ready | 61 | 4 | 99 |
| `tools/dev/navigation-benchmark/src/types.ts` | ready | 52 | 0 | 100 |
| `tools/dev/unit-tests/src/shards.ts` | ready | 119 | 5 | 93 |
| `tools/generate/authoring-reference/src/artifacts.ts` | caution | 27 | 2 | 92 |
| `extensions/chrome/build.ts` | ready | 41 | 0 | 97 |
| `packages/cloud/src/server/api/` | caution | 146 | 2 | 93 |
| `packages/design-jsx/src/index.ts` | ready | 153 | 0 | 91 |
| `packages/mcp/src/result.ts` | ready | 45 | 5 | 100 |
| `packages/mcp/src/skill/` | caution | 157 | 3 | 90 |
| `packages/pen/src/instances.ts` | caution | 215 | 2 | 81 |
| `packages/scene-graph/src/components/` | ready | 356 | 19 | 83 |
| `packages/scene-graph/src/constants.ts` | ready | 81 | 0 | 93 |
| `src/app/ai/chat/context-window/` | keep | 134 | 9 | 90 |
| `src/app/ai/explore/` | keep | 190 | 9 | 93 |
| `src/app/ai/models/settings/` | keep | 205 | 4 | 92 |
| `src/app/ai/skills/settings/` | keep | 197 | 2 | 91 |
| `src/app/ai/tools/vision/` | ready | 111 | 3 | 91 |
| `src/app/code/script/sandbox/` | ready | 269 | 7 | 83 |
| `src/app/editor/design-memory/` | ready | 72 | 8 | 94 |
| `src/app/editor/image-ai/settings/` | keep | 191 | 2 | 92 |
| `src/app/settings/navigation/` | keep | 86 | 3 | 92 |
| `vite/automation.ts` | ready | 47 | 4 | 100 |
| `packages/core/src/canvas/paths/` | caution | 456 | 4 | 85 |
| `packages/core/src/canvas/text/preparation/` | caution | 240 | 3 | 88 |
| `packages/core/src/editor/pages/` | caution | 39 | 1 | 100 |
| `packages/core/src/io/formats/` | caution | 117 | 3 | 89 |
| `packages/design-jsx/src/order.ts` | ready | 84 | 1 | 96 |
| `packages/scene-graph/src/design-memory/` | caution | 171 | 9 | 90 |
| `packages/scene-graph/src/events.ts` | caution | 18 | 1 | 99 |
| `packages/scene-graph/src/slots/` | caution | 562 | 27 | 71 |
| `packages/vue/src/canvas/eyedropper/` | keep | 133 | 7 | 90 |
| `packages/vue/src/canvas/labels/` | keep | 43 | 1 | 100 |
| `packages/vue/src/controls/layout/` | keep | 503 | 10 | 90 |
| `packages/vue/src/controls/prop-scrub/` | caution | 40 | 1 | 100 |
| `packages/vue/src/editor/menu-model/` | keep | 282 | 5 | 87 |
| `packages/vue/src/editor/tool-cursor/` | ready | 42 | 1 | 100 |
| `packages/vue/src/shared/input/connector/` | caution | 170 | 7 | 91 |
| `packages/web-capture/src/index.ts` | ready | 41 | 0 | 100 |
| `packages/web-capture/src/styles.ts` | ready | 157 | 2 | 90 |
| `src/app/ai/chat/entry/` | ready | 175 | 7 | 88 |
| `src/app/ai/providers/openrouter/` | ready | 125 | 6 | 90 |
| `src/app/diagnostics/events/` | ready | 287 | 12 | 90 |
| `src/app/performance/navigation/` | caution | 193 | 2 | 88 |
| `src/app/settings/fonts/` | keep | 155 | 1 | 90 |
| `src/app/shell/menu/actions/` | caution | 186 | 5 | 89 |
| `src/app/usage/settings/` | keep | 36 | 1 | 100 |
| `tools/checks/type-shapes/src/index.ts` | ready | 93 | 0 | 92 |
| `tools/generate/brand/src/cache.ts` | ready | 105 | 4 | 83 |
| `tools/generate/mermaid-sources/src/releases.ts` | ready | 39 | 3 | 85 |
| `packages/core/src/cache/` | caution | 181 | 1 | 75 |
| `packages/core/src/constants.ts` | ready | 220 | 0 | 87 |
| `packages/core/src/editor/history/snapshot/` | caution | 142 | 5 | 86 |
| `packages/core/src/editor/read-only/` | caution | 227 | 4 | 87 |
| `packages/core/src/tools/calc/` | caution | 113 | 2 | 88 |
| `packages/dom-css/src/cssom/` | caution | 51 | 1 | 95 |
| `packages/mermaid/src/label.ts` | ready | 26 | 1 | 86 |
| `packages/pen/src/index.ts` | ready | 30 | 0 | 100 |
| `packages/pen/src/read.ts` | caution | 129 | 4 | 84 |
| `packages/scene-graph/src/source-metadata.ts` | caution | 18 | 1 | 97 |
| `packages/scene-graph/src/undo.ts` | caution | 265 | 1 | 80 |
| `packages/vue/src/canvas/auto-layout/` | keep | 73 | 1 | 99 |
| `packages/vue/src/shared/font-status/` | keep | 19 | 1 | 98 |
| `packages/vue/src/shared/input/auto-layout/` | caution | 457 | 8 | 84 |
| `src/app/automation/execution/` | ready | 58 | 5 | 94 |
| `src/app/cloud/ai/` | keep | 91 | 3 | 87 |
| `src/app/cloud/invitations/` | keep | 165 | 8 | 88 |
| `src/app/code/sandbox/worker/` | blocked | 117 | 1 | 84 |
| `src/app/diagnostics/settings/` | keep | 67 | 1 | 92 |
| `src/app/editor/profiler/` | caution | 23 | 1 | 100 |
| `src/app/settings/credentials/preferences/` | keep | 105 | 2 | 88 |
| `src/components/preparation/` | caution | 34 | 2 | 100 |
| `src/constants.ts` | ready | 73 | 2 | 90 |
| `tools/checks/docs/src/integrity.ts` | ready | 244 | 1 | 71 |
| `tools/checks/i18n/src/check-locales.ts` | ready | 198 | 0 | 69 |
| `tools/ci/policy/src/cloud-inputs.ts` | ready | 61 | 1 | 89 |
| `tools/dev/navigation-benchmark/src/scenario.ts` | caution | 62 | 1 | 95 |
| `extensions/chrome/src/i18n.ts` | caution | 23 | 2 | 100 |
| `packages/cli/src/tool-data.ts` | caution | 121 | 5 | 86 |
| `packages/cloud/src/runtime/postgres/` | caution | 24 | 1 | 100 |
| `packages/core/src/canvas/text/paragraph/` | caution | 381 | 9 | 85 |
| `packages/core/src/design-jsx/` | caution | 134 | 3 | 83 |
| `packages/core/src/icons/sf-symbols/` | caution | 193 | 2 | 79 |
| `packages/design-jsx/src/components.ts` | caution | 90 | 15 | 100 |
| `packages/drawio/src/index.ts` | ready | 23 | 1 | 100 |
| `packages/harness/src/index.ts` | ready | 24 | 0 | 100 |
| `packages/harness/src/service.ts` | caution | 109 | 1 | 86 |
| `packages/mcp/src/stdio/` | caution | 315 | 1 | 85 |
| `packages/pen/src/text.ts` | caution | 89 | 1 | 100 |
| `packages/scene-graph/src/browser-node/` | ready | 64 | 3 | 90 |
| `packages/scene-graph/src/primitives/` | ready | 48 | 0 | 94 |
| `packages/vue/src/canvas/pencil/` | caution | 23 | 3 | 100 |
| `packages/vue/src/controls/selection-colors/` | keep | 44 | 1 | 100 |
| `packages/vue/src/i18n/locales/de/` | ready | 81 | 0 | 100 |
| `packages/vue/src/i18n/locales/es/` | ready | 81 | 0 | 100 |
| `packages/vue/src/i18n/locales/fr/` | ready | 81 | 0 | 100 |
| `packages/vue/src/i18n/locales/id/` | ready | 81 | 0 | 100 |
| `packages/vue/src/i18n/locales/it/` | ready | 81 | 0 | 100 |
| `packages/vue/src/i18n/locales/ja/` | ready | 81 | 0 | 100 |
| `packages/vue/src/i18n/locales/pl/` | ready | 81 | 0 | 100 |
| `packages/vue/src/i18n/locales/ru/` | ready | 81 | 0 | 100 |
| `packages/vue/src/i18n/locales/zh-cn/` | ready | 81 | 0 | 100 |
| `packages/vue/src/primitives/GradientEditor/` | keep | 307 | 1 | 85 |
| `packages/vue/src/shared/` | keep | 94 | 7 | 82 |
| `packages/vue/src/shared/input/sticky/` | keep | 206 | 5 | 89 |
| `packages/vue/src/testing/` | keep | 106 | 7 | 83 |
| `src/app/ai/attachment/presentation/` | keep | 42 | 3 | 95 |
| `src/app/document/` | caution | 90 | 5 | 86 |
| `src/app/editor/canvas/` | keep | 188 | 11 | 77 |
| `src/app/editor/overrides/` | caution | 22 | 1 | 100 |
| `src/app/editor/vectorize/settings/` | keep | 25 | 1 | 100 |
| `src/app/plugins/pointer/` | keep | 129 | 6 | 87 |
| `src/app/plugins/sandbox/worker/` | caution | 93 | 1 | 86 |
| `src/app/presence/logo/` | caution | 120 | 3 | 85 |
| `src/app/shell/markdown/` | ready | 27 | 1 | 100 |
| `src/app/storage/save-to/` | keep | 160 | 7 | 87 |
| `src/components/settings/skills/` | keep | 234 | 1 | 86 |
| `tools/checks/test-homes/src/index.ts` | ready | 21 | 0 | 97 |
| `tools/dev/cloud/src/config.ts` | ready | 86 | 2 | 100 |
| `tools/release/package-artifacts/src/workspace/` | ready | 96 | 5 | 80 |
| `vite/server.ts` | blocked | 44 | 1 | 95 |
| `extensions/chrome/src/payload.ts` | ready | 24 | 2 | 99 |
| `extensions/chrome/src/schema.ts` | ready | 17 | 0 | 100 |
| `extensions/vscode/src/commands/` | keep | 46 | 3 | 93 |
| `extensions/vscode/src/embed/` | caution | 224 | 2 | 80 |
| `packages/cloud/src/contract/admin/` | ready | 158 | 0 | 99 |
| `packages/cloud/src/runtime/node/entitlements/` | caution | 47 | 1 | 93 |
| `packages/design-jsx/src/enums.ts` | caution | 153 | 1 | 84 |
| `packages/design-jsx/src/schema.ts` | caution | 205 | 5 | 82 |
| `packages/design-jsx/src/transform.ts` | ready | 56 | 2 | 90 |
| `packages/mcp/src/auth.ts` | ready | 17 | 3 | 99 |
| `packages/mcp/src/browser-rpc.ts` | ready | 404 | 2 | 75 |
| `packages/mcp/src/http-options.ts` | ready | 17 | 0 | 100 |
| `packages/mermaid/src/index.ts` | ready | 13 | 0 | 100 |
| `packages/scene-graph/src/variations/` | caution | 481 | 17 | 71 |
| `packages/vue/src/controls/component-props/` | keep | 474 | 9 | 81 |
| `packages/vue/src/controls/connector/` | keep | 72 | 1 | 100 |
| `packages/vue/src/controls/position/` | keep | 117 | 1 | 100 |
| `packages/vue/src/controls/shape-with-text/` | keep | 103 | 1 | 98 |
| `packages/vue/src/controls/variants/` | keep | 124 | 1 | 96 |
| `packages/vue/src/editor/selection-state/` | keep | 132 | 4 | 84 |
| `packages/vue/src/shared/search/` | caution | 12 | 2 | 100 |
| `src/app/ai/attachment/text/` | ready | 136 | 4 | 84 |
| `src/app/ai/chat/tool-calls/` | caution | 186 | 14 | 74 |
| `src/app/ai/models/reasoning/` | caution | 144 | 5 | 84 |
| `src/app/ai/providers/pairdraw/` | keep | 95 | 4 | 85 |
| `src/app/document/export/video/` | keep | 263 | 7 | 84 |
| `src/app/document/io/imports/` | ready | 113 | 4 | 73 |
| `src/app/editor/layout/` | ready | 19 | 2 | 100 |
| `src/app/integrations/storage/settings/` | keep | 300 | 3 | 81 |
| `src/components/cloud/integration/` | keep | 20 | 0 | 99 |
| `src/components/properties/script/` | keep | 115 | 0 | 96 |
| `src/components/properties/shader-effect/` | keep | 40 | 0 | 99 |
| `src/theme/motion/` | caution | 37 | 1 | 94 |
| `src/theme/panel/` | ready | 105 | 0 | 98 |
| `src/theme/variables/` | ready | 120 | 0 | 100 |
| `tools/checks/i18n/src/quality.ts` | ready | 14 | 3 | 100 |
| `tools/generate/brand/src/artwork.ts` | ready | 66 | 4 | 84 |
| `tools/generate/builtin-skills/src/skills.ts` | ready | 142 | 4 | 87 |
| `tools/generate/landing-posters/src/capture.ts` | caution | 107 | 1 | 85 |
| `tools/generate/visual-oracles/src/document/` | ready | 224 | 3 | 83 |
| `vite/aliases.ts` | ready | 109 | 1 | 98 |
| `extensions/vscode/src/extension.ts` | keep | 74 | 5 | 93 |
| `extensions/vscode/src/host.ts` | keep | 15 | 0 | 98 |
| `packages/core/src/editor/components/behaviours/` | caution | 250 | 2 | 88 |
| `packages/core/src/editor/state/` | caution | 101 | 5 | 94 |
| `packages/core/src/io/formats/svg/text/` | caution | 559 | 7 | 74 |
| `packages/core/src/library/builtin/` | caution | 129 | 2 | 97 |
| `packages/core/src/tools/codegen/` | caution | 378 | 1 | 74 |
| `packages/core/src/tools/styles/` | caution | 209 | 2 | 94 |
| `packages/dom-css/src/import/jsx/` | caution | 201 | 7 | 75 |
| `packages/emit/src/index.ts` | ready | 4 | 0 | 100 |
| `packages/mcp/src/root.ts` | caution | 4 | 1 | 100 |
| `packages/scene-graph/src/canvas-layout.ts` | caution | 57 | 4 | 96 |
| `packages/vue/src/controls/undo-batch/` | keep | 45 | 1 | 91 |
| `src/app/ai/attachment/` | caution | 10 | 2 | 100 |
| `src/app/cloud/integration/` | caution | 50 | 1 | 90 |
| `src/app/code/layers/` | keep | 120 | 2 | 97 |
| `src/app/editor/active-store/` | keep | 61 | 8 | 87 |
| `src/app/editor/toolbar/` | ready | 295 | 15 | 77 |
| `src/app/shell/support/boot/` | keep | 87 | 4 | 83 |
| `src/components/chat/transcript/` | keep | 92 | 1 | 96 |
| `src/components/cloud-portal/auth/` | keep | 219 | 0 | 97 |
| `src/components/fonts/` | keep | 120 | 0 | 93 |
| `src/components/properties/component-properties/variant/` | keep | 106 | 0 | 94 |
| `src/components/properties/layout/alignment/` | keep | 98 | 0 | 96 |
| `src/components/properties/layout/guides/` | keep | 180 | 0 | 94 |
| `src/components/properties/variable-modes/` | keep | 80 | 1 | 97 |
| `src/theme/cloud-portal/` | ready | 115 | 0 | 97 |
| `src/theme/input/` | ready | 123 | 0 | 96 |
| `tools/ci/policy/src/policy.ts` | ready | 82 | 3 | 91 |
| `tools/ci/pr-review-guidance/src/index.ts` | ready | 191 | 6 | 81 |
| `tools/dev/navigation-benchmark/src/replay.ts` | caution | 76 | 1 | 88 |
| `tools/generate/demo/src/document/player/` | keep | 209 | 5 | 97 |
| `tools/generate/visual-oracles/src/document/capture/` | ready | 89 | 3 | 97 |
| `extensions/chrome/src/popup.ts` | ready | 94 | 0 | 91 |
| `extensions/vscode/src/webview/` | ready | 216 | 4 | 81 |
| `packages/cli/src/commands/export/storybook/` | ready | 404 | 8 | 68 |
| `packages/cloud/src/server/internal/` | ready | 86 | 3 | 95 |
| `packages/core/src/editor/variations/` | caution | 215 | 4 | 93 |
| `packages/core/src/tools/registry/` | ready | 333 | 0 | 94 |
| `packages/core/src/xpath.ts` | caution | 286 | 3 | 74 |
| `packages/dom-css/src/types.ts` | ready | 45 | 0 | 90 |
| `packages/fig/src/instance-overrides/style/` | ready | 159 | 2 | 85 |
| `packages/harness/src/session-store.ts` | caution | 63 | 1 | 85 |
| `packages/mcp/src/json.ts` | ready | 1 | 0 | 100 |
| `packages/pen/src/effects.ts` | caution | 57 | 1 | 100 |
| `packages/pen/src/imports.ts` | caution | 127 | 2 | 80 |
| `packages/pen/src/nodes.ts` | caution | 355 | 4 | 78 |
| `packages/scene-graph/src/copy.ts` | ready | 296 | 18 | 77 |
| `packages/scene-graph/src/empty-values.ts` | caution | 83 | 1 | 86 |
| `packages/scene-graph/src/variant-properties.ts` | caution | 111 | 4 | 85 |
| `packages/vue/src/canvas/islands/` | keep | 321 | 5 | 78 |
| `packages/vue/src/controls/sticky/` | keep | 63 | 1 | 100 |
| `packages/vue/src/lifecycle/retention/` | keep | 71 | 5 | 83 |
| `packages/vue/src/primitives/FontPicker/` | keep | 187 | 1 | 80 |
| `packages/vue/src/shared/drag/` | keep | 179 | 1 | 76 |
| `packages/web-capture/src/design-document.ts` | caution | 298 | 1 | 89 |
| `src/app/cloud/versions/` | keep | 303 | 18 | 78 |
| `src/app/collab/voice/` | keep | 366 | 3 | 68 |
| `src/app/editor/` | ready | 212 | 1 | 95 |
| `src/app/editor/place/` | caution | 86 | 2 | 80 |
| `src/app/editor/variations/` | keep | 56 | 1 | 100 |
| `src/app/storage/workspace/` | caution | 206 | 7 | 72 |
| `src/components/chat/failure/` | keep | 146 | 1 | 96 |
| `src/components/properties/constraints/` | keep | 117 | 0 | 96 |
| `src/components/properties/layout/flex/` | keep | 119 | 0 | 96 |
| `src/theme/button/` | ready | 139 | 0 | 95 |
| `src/theme/collaboration/` | ready | 125 | 0 | 95 |
| `src/theme/feedback/` | ready | 189 | 0 | 95 |
| `src/theme/select/` | ready | 185 | 0 | 95 |
| `src/theme/slides/` | ready | 62 | 0 | 100 |
| `tools/checks/cloud-off/src/index.ts` | blocked | 33 | 0 | 83 |
| `tools/checks/docs/src/check.ts` | ready | 89 | 0 | 91 |
| `tools/generate/brand/src/validate.ts` | ready | 118 | 4 | 78 |
| `packages/cli/src/commands/documents/` | ready | 150 | 0 | 94 |
| `packages/cloud/src/email/` | caution | 415 | 1 | 77 |
| `packages/core/src/canvas/issues/` | caution | 57 | 1 | 98 |
| `packages/core/src/editor/clipboard/paste/` | caution | 418 | 11 | 68 |
| `packages/core/src/prototype/smart-animate/` | caution | 262 | 2 | 80 |
| `packages/design-jsx/src/shapes-with-text.ts` | caution | 59 | 3 | 99 |
| `packages/design-jsx/src/stickies.ts` | caution | 60 | 3 | 97 |
| `packages/scene-graph/src/paints/` | ready | 57 | 0 | 99 |
| `packages/vue/src/canvas/pointer/` | keep | 176 | 2 | 93 |
| `packages/vue/src/controls/color-variable-binding/` | ready | 59 | 1 | 99 |
| `packages/vue/src/controls/variable-binding/` | keep | 58 | 1 | 91 |
| `packages/vue/src/i18n/messages/variables/` | ready | 194 | 0 | 94 |
| `packages/vue/src/primitives/Fill/` | keep | 266 | 4 | 79 |
| `packages/vue/src/primitives/PageList/` | keep | 75 | 2 | 93 |
| `packages/web-capture/src/parse.ts` | caution | 179 | 3 | 77 |
| `packages/web-capture/src/schema.ts` | ready | 57 | 0 | 98 |
| `src/app/automation/webmcp/` | keep | 220 | 6 | 76 |
| `src/app/document/io/save/` | ready | 273 | 8 | 78 |
| `src/app/editor/flash/` | caution | 50 | 1 | 100 |
| `src/app/shell/motion/` | keep | 30 | 2 | 90 |
| `src/components/canvas/labels/` | keep | 63 | 1 | 97 |
| `src/components/chat/review/` | keep | 55 | 1 | 99 |
| `src/components/photo-picker/` | keep | 63 | 0 | 98 |
| `src/components/properties/blend-mode/` | keep | 58 | 2 | 98 |
| `src/components/properties/layout/grid/` | keep | 50 | 0 | 100 |
| `src/components/properties/prototype/` | keep | 328 | 0 | 92 |
| `src/components/settings/storage/` | keep | 103 | 0 | 93 |
| `src/components/variables/formula-field/dialects/` | caution | 230 | 2 | 76 |
| `src/theme/binding/` | ready | 49 | 0 | 100 |
| `src/theme/chat/agent/` | ready | 50 | 0 | 100 |
| `src/theme/collaboration/avatar/` | ready | 49 | 0 | 100 |
| `packages/cli/src/shell/` | ready | 199 | 3 | 75 |
| `packages/cloud/src/admin/operations/` | caution | 67 | 1 | 94 |
| `packages/cloud/src/email/templates/` | keep | 181 | 2 | 91 |
| `packages/core/src/editor/structure/group/` | caution | 88 | 4 | 86 |
| `packages/core/src/index.ts` | ready | 1 | 0 | 95 |
| `packages/core/src/io/formats/fig/export/patch/` | caution | 588 | 3 | 57 |
| `packages/core/src/kiwi/fig/session/archive/` | caution | 334 | 10 | 68 |
| `packages/design-jsx/src/jsx-runtime.ts` | ready | 44 | 2 | 99 |
| `packages/scene-graph/src/index.ts` | ready | 4 | 0 | 95 |
| `packages/scene-graph/src/preview.ts` | caution | 82 | 1 | 91 |
| `packages/vue/src/canvas/links/` | keep | 65 | 1 | 95 |
| `packages/vue/src/controls/behaviour/` | ready | 236 | 1 | 90 |
| `packages/vue/src/controls/color-model/` | keep | 373 | 21 | 76 |
| `packages/vue/src/controls/effects/` | keep | 240 | 9 | 87 |
| `packages/vue/src/controls/okhcl/` | keep | 150 | 6 | 90 |
| `packages/vue/src/editor/context/` | keep | 17 | 2 | 92 |
| `packages/vue/src/internal/scene-computed/` | keep | 12 | 1 | 93 |
| `packages/vue/src/primitives/SegmentedControl/` | keep | 125 | 0 | 91 |
| `packages/vue/src/primitives/TypographyControls/` | keep | 40 | 0 | 100 |
| `packages/web-capture/src/html.ts` | caution | 81 | 1 | 90 |
| `src/app/ai/agents/pi/` | ready | 129 | 3 | 73 |
| `src/app/ai/attachment/node/` | caution | 44 | 1 | 100 |
| `src/app/ai/prompts/` | ready | 248 | 5 | 69 |
| `src/app/ai/skills/builtin-loaders/brand/` | ready | 46 | 0 | 100 |
| `src/app/automation/mcp/clients/json/` | caution | 388 | 5 | 63 |
| `src/app/editor/clipboard/system/` | caution | 235 | 3 | 75 |
| `src/app/editor/statuses/` | keep | 215 | 3 | 85 |
| `src/app/http/` | ready | 1 | 0 | 96 |
| `src/app/i18n/notifications/` | ready | 217 | 1 | 76 |
| `src/app/plugins/` | keep | 469 | 31 | 72 |
| `src/app/runtime/` | caution | 190 | 4 | 76 |
| `src/app/settings/` | keep | 235 | 7 | 76 |
| `src/app/settings/media/` | keep | 96 | 1 | 90 |
| `src/app/shell/notifications/` | keep | 136 | 3 | 69 |
| `src/cloud/` | keep | 158 | 1 | 91 |
| `src/components/chat/stories/` | keep | 338 | 3 | 90 |
| `src/components/cloud/account/` | keep | 40 | 0 | 100 |
| `src/components/properties/arc/` | keep | 98 | 0 | 91 |
| `src/components/properties/component-properties/instance-update/` | keep | 87 | 1 | 91 |
| `src/components/properties/effects/` | keep | 44 | 0 | 100 |
| `src/components/properties/layout/size/` | keep | 148 | 0 | 92 |
| `src/components/properties/paint/` | keep | 150 | 7 | 91 |
| `src/components/properties/variations/` | keep | 46 | 0 | 100 |
| `src/components/settings/` | keep | 130 | 0 | 91 |
| `src/components/settings/media/` | keep | 235 | 0 | 91 |
| `src/components/settings/provider-select/` | keep | 91 | 0 | 87 |
| `src/components/settings/tool-access/` | keep | 47 | 0 | 100 |
| `src/theme/dialog/` | ready | 40 | 0 | 100 |
| `src/theme/mobile/` | ready | 54 | 0 | 98 |
| `tools/generate/brand/src/web.ts` | caution | 56 | 1 | 82 |
| `tools/generate/demo/src/ensure.ts` | ready | 79 | 1 | 82 |
| `tools/generate/landing-posters/src/fingerprint.ts` | ready | 48 | 1 | 91 |
| `tools/generate/mermaid-sources/src/sources.ts` | ready | 46 | 2 | 100 |
| `tools/release/package-artifacts/src/build.ts` | caution | 62 | 1 | 88 |
| `tools/release/package-artifacts/src/npm/` | ready | 56 | 3 | 97 |
| `tools/release/package-artifacts/src/publish/` | ready | 139 | 4 | 71 |
| `wdio.conf.ts` | ready | 41 | 0 | 100 |
| `packages/cli/src/session/` | ready | 206 | 18 | 74 |
| `packages/cloud/src/admin/audit/` | caution | 126 | 1 | 89 |
| `packages/cloud/src/server/objects/` | ready | 84 | 0 | 88 |
| `packages/cloud/src/server/sharing/grants/` | caution | 76 | 1 | 90 |
| `packages/core/src/canvas/gradients/` | caution | 36 | 1 | 100 |
| `packages/core/src/clipboard/` | caution | 308 | 3 | 67 |
| `packages/core/src/design-jsx/preview/` | caution | 181 | 2 | 82 |
| `packages/core/src/icons/material-symbols/` | caution | 309 | 8 | 59 |
| `packages/design-jsx/src/helpers.ts` | ready | 134 | 1 | 87 |
| `packages/design-jsx/src/reference/` | ready | 46 | 0 | 97 |
| `packages/drawio/src/model.ts` | ready | 49 | 0 | 97 |
| `packages/fig/src/node-change/export/assignments/` | caution | 218 | 4 | 87 |
| `packages/mcp/src/stdio.ts` | ready | 109 | 0 | 89 |
| `packages/scene-graph/src/buffered-events.ts` | caution | 53 | 2 | 88 |
| `packages/scene-graph/src/grid-values.ts` | caution | 35 | 1 | 100 |
| `packages/scene-graph/src/hit-test/` | caution | 290 | 8 | 86 |
| `packages/vue/src/primitives/AppearanceControls/` | keep | 60 | 0 | 94 |
| `packages/vue/src/primitives/ChannelSlider/` | keep | 135 | 2 | 88 |
| `packages/vue/src/primitives/LayoutControls/` | keep | 91 | 2 | 89 |
| `packages/vue/src/primitives/PositionControls/` | keep | 34 | 0 | 100 |
| `src/app/ai/providers/vertex/` | ready | 151 | 7 | 73 |
| `src/app/cloud/documents/` | keep | 288 | 16 | 75 |
| `src/app/editor/canvas/menu/` | keep | 490 | 6 | 73 |
| `src/components/chat/input/` | keep | 168 | 1 | 81 |
| `src/components/figjam/` | keep | 99 | 2 | 90 |
| `src/components/font-picker/` | keep | 50 | 0 | 96 |
| `src/components/image-ai/` | keep | 138 | 0 | 89 |
| `src/components/layers/` | keep | 45 | 0 | 97 |
| `src/components/properties/component-properties/instance-swap/` | keep | 98 | 1 | 89 |
| `src/components/properties/design-memory/` | keep | 47 | 0 | 98 |
| `src/components/properties/selection/` | keep | 34 | 0 | 100 |
| `src/components/properties/shared-style/` | keep | 210 | 2 | 88 |
| `src/components/properties/status/` | keep | 36 | 0 | 100 |
| `src/components/properties/stroke/` | keep | 160 | 0 | 90 |
| `src/components/selection/` | keep | 81 | 0 | 89 |
| `src/components/settings/chat/` | keep | 39 | 0 | 100 |
| `src/components/settings/fonts/` | keep | 37 | 0 | 100 |
| `src/theme/canvas/` | ready | 33 | 0 | 100 |
| `src/theme/list/` | ready | 33 | 0 | 100 |
| `src/theme/settings/` | ready | 57 | 0 | 95 |
| `src/theme/shader-mode/` | ready | 36 | 0 | 100 |
| `tools/generate/brand/src/generate.ts` | ready | 36 | 1 | 89 |
| `tools/generate/visual-oracles/src/cli.ts` | ready | 38 | 0 | 100 |
| `vite/pwa/` | ready | 42 | 1 | 99 |
| `extensions/chrome/src/notice.ts` | caution | 27 | 1 | 100 |
| `extensions/vscode/src/fig/` | keep | 296 | 6 | 71 |
| `packages/cli/src/headless.ts` | caution | 243 | 11 | 67 |
| `packages/cloud/src/runtime/cloudflare/` | ready | 368 | 7 | 72 |
| `packages/cloud/src/runtime/node/email/` | caution | 143 | 5 | 86 |
| `packages/core/src/editor/components/slots/` | caution | 236 | 6 | 72 |
| `packages/core/src/tools/script/` | caution | 48 | 2 | 95 |
| `packages/design-jsx/src/fields.ts` | caution | 28 | 1 | 100 |
| `packages/design-jsx/src/figjam-text.ts` | caution | 29 | 2 | 100 |
| `packages/harness/src/backends/` | caution | 188 | 1 | 71 |
| `packages/mcp/src/server.ts` | caution | 396 | 1 | 72 |
| `packages/pen/src/slots.ts` | caution | 29 | 2 | 100 |
| `packages/vue/example/src/` | keep | 29 | 0 | 99 |
| `packages/vue/src/canvas/overlays/` | keep | 29 | 1 | 100 |
| `packages/vue/src/primitives/ConstraintsControl/` | keep | 42 | 0 | 96 |
| `packages/vue/src/shared/input/line/` | caution | 37 | 2 | 97 |
| `packages/vue/src/shared/input/pan/` | keep | 153 | 2 | 87 |
| `src/app/ai/browser/` | caution | 275 | 7 | 73 |
| `src/app/ai/providers/` | caution | 178 | 4 | 72 |
| `src/app/ai/skills/builtin-loaders/design-system/` | ready | 30 | 0 | 100 |
| `src/app/diagnostics/events/storage/` | caution | 31 | 2 | 100 |
| `src/app/editor/clipboard/paste/` | keep | 297 | 14 | 73 |
| `src/app/editor/preparation/` | keep | 410 | 4 | 61 |
| `src/app/libraries/catalog/` | caution | 400 | 7 | 72 |
| `src/app/research/` | caution | 307 | 7 | 66 |
| `src/app/storage/idb/` | caution | 113 | 4 | 71 |
| `src/components/chat/attachment/` | keep | 107 | 0 | 87 |
| `src/components/cloud-portal/layout/` | keep | 90 | 0 | 86 |
| `src/components/cloud-portal/table/` | keep | 145 | 0 | 87 |
| `src/components/cloud/conflict/` | keep | 88 | 0 | 86 |
| `src/components/design-memory/` | keep | 222 | 0 | 84 |
| `src/components/home/sidebar/` | keep | 55 | 0 | 93 |
| `src/components/mobile-hud/` | keep | 35 | 0 | 98 |
| `src/components/properties/connector/` | keep | 131 | 0 | 86 |
| `src/components/properties/frame-presets/` | keep | 42 | 0 | 97 |
| `src/components/properties/item-list/` | keep | 47 | 0 | 96 |
| `src/components/properties/layout/padding/` | keep | 27 | 0 | 100 |
| `src/components/shell/` | keep | 84 | 0 | 86 |
| `src/theme/cloud/` | ready | 185 | 0 | 87 |
| `src/theme/editor/` | ready | 30 | 0 | 100 |
| `src/theme/figjam/` | ready | 29 | 0 | 99 |
| `src/theme/home/` | ready | 164 | 0 | 88 |
| `src/theme/settings/toolbar/` | ready | 30 | 0 | 100 |
| `src/theme/toggle/` | ready | 31 | 0 | 100 |
| `tools/checks/lint/src/plugin.ts` | ready | 499 | 0 | 84 |
| `tools/generate/brand/src/config.ts` | ready | 87 | 3 | 88 |
| `tools/generate/demo/src/build.ts` | ready | 81 | 3 | 88 |
| `extensions/chrome/src/content.ts` | ready | 81 | 0 | 84 |
| `extensions/vscode/build.ts` | ready | 38 | 0 | 95 |
| `extensions/vscode/src/vscode-host.ts` | keep | 19 | 0 | 100 |
| `packages/cloud/src/admin/email/` | caution | 133 | 1 | 86 |
| `packages/cloud/src/ai-relay/db/` | caution | 48 | 2 | 93 |
| `packages/core/src/canvas/renderer/tiles/` | ready | 985 | 18 | 73 |
| `packages/core/src/editor/bridges/` | caution | 280 | 8 | 84 |
| `packages/core/src/layout.ts` | caution | 599 | 4 | 63 |
| `packages/core/src/node/` | caution | 398 | 4 | 67 |
| `packages/pen/src/document-libraries.ts` | caution | 36 | 3 | 96 |
| `packages/scene-graph/src/yield.ts` | caution | 16 | 1 | 100 |
| `packages/vue/src/canvas/islands/controls/` | keep | 352 | 7 | 84 |
| `packages/vue/src/canvas/statuses/` | keep | 43 | 1 | 94 |
| `packages/vue/src/controls/document-colors/` | keep | 22 | 2 | 99 |
| `packages/vue/src/controls/mask/` | keep | 17 | 1 | 100 |
| `packages/vue/src/document/workspace/` | keep | 320 | 2 | 67 |
| `packages/vue/src/primitives/PropertyGrid/` | keep | 25 | 0 | 99 |
| `src/app/ai/agents/` | ready | 16 | 1 | 100 |
| `src/app/ai/attachment/image/` | ready | 257 | 11 | 69 |
| `src/app/ai/skills/builtin-loaders/emil-design-eng/` | ready | 18 | 0 | 100 |
| `src/app/document/drafts/` | keep | 274 | 9 | 68 |
| `src/app/editor/photos/` | keep | 137 | 2 | 84 |
| `src/app/slides/` | keep | 411 | 16 | 70 |
| `src/app/storage/` | ready | 112 | 4 | 55 |
| `src/boot.ts` | keep | 56 | 1 | 92 |
| `src/components/brand/` | keep | 58 | 0 | 90 |
| `src/components/canvas/` | keep | 181 | 0 | 85 |
| `src/components/chat/reference/` | keep | 110 | 0 | 82 |
| `src/components/chat/usage/` | keep | 96 | 0 | 84 |
| `src/components/cloud-portal/` | keep | 111 | 0 | 85 |
| `src/components/commands/` | keep | 72 | 1 | 87 |
| `src/components/home/search/` | keep | 74 | 1 | 86 |
| `src/components/home/storage/` | keep | 86 | 0 | 86 |
| `src/components/properties/icon/` | keep | 143 | 0 | 86 |
| `src/components/properties/shape-with-text/` | keep | 152 | 0 | 84 |
| `src/components/settings/agents/` | keep | 223 | 2 | 84 |
| `src/components/settings/diagnostics/` | keep | 108 | 0 | 86 |
| `src/components/settings/notifications/` | keep | 17 | 0 | 100 |
| `src/components/ui/drop/` | keep | 58 | 1 | 91 |
| `src/main.ts` | ready | 33 | 0 | 96 |
| `src/router.ts` | keep | 23 | 0 | 100 |
| `src/theme/clipboard/` | ready | 23 | 0 | 100 |
| `src/theme/date/` | ready | 23 | 0 | 100 |
| `src/theme/paint/` | ready | 29 | 0 | 97 |
| `src/theme/settings/ai-setup/` | ready | 19 | 0 | 100 |
| `src/theme/table/` | ready | 18 | 0 | 100 |
| `src/theme/tabs/` | ready | 22 | 0 | 100 |
| `tools/checks/secret-scan/src/index.ts` | ready | 16 | 0 | 100 |
| `tools/dev/navigation-benchmark/src/chromium-trace.ts` | caution | 50 | 1 | 92 |
| `tools/generate/emoji-metrics/src/generate.ts` | ready | 37 | 0 | 95 |
| `tools/generate/emoji-metrics/src/keycap.ts` | ready | 41 | 2 | 94 |
| `tools/generate/landing-posters/src/generate.ts` | ready | 70 | 0 | 88 |
| `tools/release/package-artifacts/src/tarball.ts` | ready | 96 | 8 | 73 |
| `vite/cloud-site.ts` | caution | 17 | 1 | 100 |
| `knip.ts` | ready | 192 | 0 | 79 |
| `packages/cli/src/index.ts` | ready | 153 | 1 | 64 |
| `packages/cli/src/options.ts` | ready | 34 | 5 | 94 |
| `packages/cloud/src/admin/` | ready | 98 | 10 | 84 |
| `packages/core/src/canvaskit.ts` | caution | 21 | 2 | 82 |
| `packages/core/src/tools/structure/` | ready | 620 | 0 | 76 |
| `packages/design-jsx/src/reference.ts` | ready | 15 | 0 | 100 |
| `packages/docs/programmable/sdk/api/components/` | ready | 76 | 0 | 98 |
| `packages/fig/src/schema.ts` | ready | 30 | 0 | 95 |
| `packages/harness/src/stdio.ts` | ready | 140 | 0 | 80 |
| `packages/harness/src/typescript-dependencies.ts` | caution | 21 | 1 | 98 |
| `packages/mermaid/src/source.ts` | ready | 37 | 1 | 93 |
| `packages/scene-graph/src/bindings.ts` | caution | 18 | 1 | 99 |
| `packages/vue/src/controls/fill/` | ready | 10 | 1 | 100 |
| `public/oauth/` | ready | 11 | 0 | 100 |
| `src/App.vue` | keep | 74 | 0 | 85 |
| `src/app/ai/models/picker/` | caution | 34 | 1 | 94 |
| `src/app/ai/skills/builtin-loaders/break-ui/` | ready | 8 | 0 | 100 |
| `src/app/ai/skills/builtin-loaders/frontend-design/` | ready | 14 | 0 | 100 |
| `src/app/cache/` | ready | 145 | 8 | 64 |
| `src/app/plugins/sandbox/` | keep | 468 | 8 | 65 |
| `src/components/ColorPicker/` | keep | 61 | 0 | 88 |
| `src/components/MobileHud/` | keep | 199 | 2 | 83 |
| `src/components/companion/` | keep | 15 | 0 | 100 |
| `src/components/embed/` | keep | 65 | 0 | 87 |
| `src/components/font-status/` | keep | 12 | 0 | 100 |
| `src/components/navigation/` | ready | 33 | 0 | 94 |
| `src/components/preparation/tab/` | keep | 10 | 0 | 100 |
| `src/components/properties/panel/` | keep | 10 | 0 | 100 |
| `src/components/properties/scale/` | keep | 90 | 0 | 83 |
| `src/components/properties/sticky/` | keep | 144 | 0 | 83 |
| `src/components/properties/text-content/` | keep | 12 | 0 | 100 |
| `src/components/properties/visibility/` | keep | 14 | 0 | 100 |
| `src/components/save-to/` | keep | 132 | 0 | 82 |
| `src/components/settings/agents/stories/` | caution | 15 | 1 | 100 |
| `src/components/settings/credentials/` | keep | 12 | 0 | 100 |
| `src/components/shapes/` | keep | 144 | 1 | 83 |
| `src/components/ui/paint/` | keep | 123 | 0 | 83 |
| `src/components/ui/tabs/` | keep | 136 | 1 | 84 |
| `src/components/updater/` | keep | 172 | 0 | 82 |
| `src/theme/document/` | ready | 8 | 0 | 100 |
| `src/theme/embed/` | ready | 13 | 0 | 100 |
| `src/updater.ts` | keep | 11 | 0 | 100 |
| `tools/checks/package-quality/src/cli.ts` | ready | 12 | 0 | 100 |
| `tools/ci/policy/src/classify.ts` | ready | 48 | 0 | 90 |
| `tools/dev/unit-tests/src/run.ts` | ready | 46 | 0 | 82 |
| `tools/generate/builtin-skills/src/check.ts` | ready | 11 | 0 | 100 |
| `tools/generate/landing-posters/src/targets.ts` | ready | 36 | 4 | 94 |
| `tools/generate/mermaid-sources/src/extract.ts` | ready | 26 | 2 | 97 |
| `tools/release/package-artifacts/src/index.ts` | ready | 12 | 0 | 100 |
| `tools/release/package-artifacts/src/process.ts` | caution | 61 | 2 | 88 |
| `tools/release/release-packages/src/cli.ts` | ready | 37 | 0 | 94 |
| `vite/import-path-transform.ts` | ready | 10 | 1 | 100 |
| `vite/raw-markdown.ts` | caution | 12 | 1 | 100 |
| `extensions/chrome/src/messages.ts` | ready | 5 | 0 | 99 |
| `lint/` | ready | 1 | 0 | 100 |
| `packages/cli/bin/` | ready | 2 | 0 | 100 |
| `packages/cli/src/commands/diff/` | ready | 334 | 2 | 79 |
| `packages/cli/src/rpc-data.ts` | caution | 32 | 1 | 94 |
| `packages/cloud/deploy/cloudflare/` | ready | 5 | 0 | 100 |
| `packages/cloud/src/ai-relay/db/migrations/` | caution | 23 | 2 | 96 |
| `packages/cloud/src/server/ai/` | caution | 135 | 5 | 81 |
| `packages/cloud/src/server/pictures/` | ready | 248 | 6 | 62 |
| `packages/cloud/src/server/quota/` | caution | 215 | 3 | 78 |
| `packages/core/src/editor/selection/` | caution | 380 | 8 | 76 |
| `packages/core/src/kiwi/fig/` | ready | 1 | 0 | 100 |
| `packages/core/src/kiwi/fig/node-change/` | ready | 1 | 0 | 100 |
| `packages/core/src/tools/prompts/` | ready | 3 | 0 | 100 |
| `packages/design-jsx/src/component-properties.ts` | caution | 356 | 8 | 69 |
| `packages/design-jsx/src/jsx-dev-runtime.ts` | ready | 1 | 0 | 100 |
| `packages/design-jsx/src/mini-react.ts` | caution | 20 | 1 | 97 |
| `packages/design-jsx/src/types.ts` | ready | 13 | 0 | 97 |
| `packages/dom-css/src/runtime/` | caution | 9 | 1 | 99 |
| `packages/dom-css/src/runtime/browser/` | caution | 437 | 2 | 59 |
| `packages/harness/src/output.ts` | caution | 9 | 1 | 98 |
| `packages/mcp/src/connect.ts` | ready | 144 | 0 | 80 |
| `packages/mcp/src/rpc-types.ts` | ready | 5 | 0 | 99 |
| `packages/pen/src/schema.ts` | ready | 311 | 0 | 81 |
| `packages/scene-graph/src/fig-compression.ts` | ready | 3 | 0 | 100 |
| `packages/scene-graph/src/ids.ts` | ready | 19 | 2 | 97 |
| `packages/vue/src/canvas/` | keep | 576 | 1 | 65 |
| `packages/vue/src/editor/events/` | keep | 10 | 1 | 98 |
| `packages/vue/src/internal/` | keep | 19 | 1 | 96 |
| `packages/vue/src/primitives/CommandPalette/` | keep | 245 | 1 | 66 |
| `packages/web-capture/src/clipboard.ts` | ready | 61 | 3 | 80 |
| `packages/web-capture/src/record.ts` | ready | 6 | 1 | 99 |
| `packages/web-capture/src/types.ts` | ready | 19 | 0 | 96 |
| `src/app/ai/models/catalog/` | keep | 331 | 8 | 63 |
| `src/app/ai/skills/builtin-loaders/learn-taste/` | ready | 6 | 0 | 100 |
| `src/app/ai/skills/builtin-loaders/mobile-native/` | ready | 6 | 0 | 100 |
| `src/app/automation/tool-access/` | ready | 3 | 0 | 99 |
| `src/app/cloud/servers/` | keep | 206 | 20 | 66 |
| `src/app/cloud/workspaces/` | keep | 190 | 11 | 81 |
| `src/app/collab/document/` | caution | 253 | 2 | 74 |
| `src/app/editor/mobile-clipboard/` | caution | 29 | 1 | 94 |
| `src/app/editor/viewport/` | caution | 7 | 1 | 100 |
| `src/app/integrations/mcp/settings/` | keep | 565 | 5 | 65 |
| `src/app/libraries/publish/` | keep | 5 | 1 | 100 |
| `src/app/shell/toast/` | ready | 21 | 1 | 95 |
| `src/components/cloud/` | keep | 5 | 0 | 100 |
| `src/components/home/design-systems/` | keep | 47 | 0 | 89 |
| `src/components/icon-picker/` | keep | 145 | 0 | 80 |
| `src/components/plugins/` | keep | 109 | 0 | 82 |
| `src/components/preparation/canvas/` | keep | 14 | 0 | 97 |
| `src/components/properties/typography/` | keep | 234 | 1 | 77 |
| `src/components/settings/general/` | keep | 154 | 0 | 82 |
| `src/components/settings/usage/` | keep | 26 | 0 | 94 |
| `src/components/statuses/` | keep | 182 | 0 | 82 |
| `src/components/ui/list/` | keep | 104 | 1 | 81 |
| `src/components/variables/formula-field/` | keep | 320 | 2 | 64 |
| `src/splash/` | ready | 6 | 0 | 100 |
| `src/theme/chat/` | ready | 470 | 1 | 81 |
| `src/theme/code/` | ready | 224 | 2 | 80 |
| `src/theme/markdown/` | ready | 7 | 0 | 100 |
| `tools/checks/lint/src/support/` | ready | 364 | 21 | 73 |
| `tools/checks/package-quality/src/packages.ts` | ready | 4 | 1 | 99 |
| `tools/generate/brand/src/desktop.ts` | ready | 62 | 1 | 80 |
| `tools/generate/builtin-skills/src/generate.ts` | ready | 4 | 0 | 100 |
| `tools/generate/demo/src/cli.ts` | ready | 2 | 0 | 100 |
| `tools/generate/mermaid-sources/src/jison.ts` | ready | 14 | 1 | 98 |
| `tools/generate/visual-oracles/src/image/` | ready | 5 | 0 | 100 |
| `tools/release/package-artifacts/src/json.ts` | ready | 17 | 2 | 97 |
| `tools/release/release-packages/src/workflow.ts` | ready | 223 | 7 | 75 |
| `vite/boot-splash/` | blocked | 119 | 1 | 75 |
| `vite/empty-node-module.ts` | ready | 1 | 0 | 100 |
| `vite/inline-script.ts` | blocked | 41 | 1 | 81 |
| `vite/node-process.ts` | ready | 2 | 0 | 100 |
| `extensions/chrome/src/worker.ts` | ready | 26 | 0 | 92 |
| `packages/cloud/src/admin/api/` | ready | 220 | 2 | 78 |
| `packages/design-jsx/src/services.ts` | ready | 21 | 0 | 94 |
| `packages/mermaid/src/detect.ts` | ready | 6 | 1 | 98 |
| `packages/scene-graph/src/text/` | ready | 488 | 40 | 52 |
| `packages/vue/src/canvas/context/` | keep | 19 | 2 | 94 |
| `packages/vue/src/editor/inline-rename/` | keep | 69 | 1 | 83 |
| `packages/vue/src/primitives/ColorPicker/` | keep | 215 | 2 | 76 |
| `src/app/ai/agents/acp/` | keep | 418 | 8 | 61 |
| `src/app/cloud/` | keep | 220 | 11 | 63 |
| `src/app/code/sandbox/` | ready | 514 | 7 | 61 |
| `src/app/editor/session/` | keep | 533 | 9 | 63 |
| `src/app/integrations/mcp/oauth/` | ready | 324 | 10 | 64 |
| `src/components/markdown/` | keep | 100 | 1 | 78 |
| `src/components/settings/layout/` | keep | 145 | 1 | 78 |
| `src/components/ui/binding/` | keep | 199 | 1 | 79 |
| `src/components/ui/date/` | keep | 73 | 0 | 81 |
| `src/components/ui/direction/` | keep | 1 | 0 | 98 |
| `src/theme/panel/field/` | ready | 22 | 0 | 93 |
| `tools/checks/package-quality/src/checks/` | ready | 224 | 9 | 70 |
| `tools/checks/package-quality/src/commands.ts` | ready | 44 | 0 | 87 |
| `tools/generate/authoring-reference/src/generate.ts` | ready | 3 | 0 | 99 |
| `tools/generate/brand/src/cli.ts` | ready | 16 | 0 | 95 |
| `tools/generate/mermaid-sources/src/checksums.ts` | ready | 12 | 2 | 96 |
| `packages/cli/src/app/` | ready | 295 | 10 | 61 |
| `packages/cloud/src/client/portal/` | caution | 412 | 6 | 77 |
| `packages/core/src/editor/shaders/` | caution | 362 | 2 | 69 |
| `packages/core/src/figma-api/fonts/` | ready | 254 | 10 | 75 |
| `packages/core/src/kiwi/fig/population/` | caution | 704 | 13 | 55 |
| `packages/core/src/profiler/` | ready | 671 | 11 | 68 |
| `packages/core/src/vector/vectorize/` | caution | 473 | 7 | 74 |
| `packages/mcp/src/index.ts` | ready | 157 | 0 | 76 |
| `packages/vue/src/primitives/PropertySection/` | keep | 190 | 0 | 76 |
| `packages/web-capture/src/format.ts` | ready | 9 | 0 | 95 |
| `packages/web-capture/src/limits.ts` | ready | 8 | 0 | 95 |
| `src/app/ai/agents/auto/` | keep | 409 | 4 | 62 |
| `src/app/ai/agents/host/` | ready | 363 | 6 | 61 |
| `src/app/ai/preview/` | keep | 584 | 9 | 49 |
| `src/app/automation/mcp/settings/` | keep | 19 | 1 | 92 |
| `src/app/document/io/watch/` | keep | 238 | 7 | 61 |
| `src/app/shell/share/` | keep | 25 | 1 | 91 |
| `src/components/cloud/invitation/` | keep | 205 | 0 | 77 |
| `src/components/export/` | keep | 224 | 0 | 78 |
| `src/components/goodies/` | keep | 156 | 0 | 77 |
| `src/components/links/` | keep | 15 | 0 | 94 |
| `src/components/settings/capability/` | keep | 228 | 1 | 77 |
| `src/components/settings/editor/` | keep | 251 | 0 | 78 |
| `src/components/settings/toolbar/` | keep | 234 | 0 | 75 |
| `src/sw.ts` | ready | 18 | 0 | 92 |
| `src/views/cloud/` | keep | 475 | 0 | 77 |
| `tools/dev/cloud/src/index.ts` | ready | 163 | 0 | 74 |
| `tools/generate/authoring-reference/src/check.ts` | ready | 12 | 0 | 94 |
| `tools/generate/demo/src/write.ts` | ready | 9 | 0 | 94 |
| `tools/release/release-packages/src/extract-release-notes.ts` | ready | 9 | 0 | 96 |
| `vite/app-source.ts` | caution | 71 | 1 | 79 |
| `vite/icons.ts` | ready | 13 | 1 | 93 |
| `packages/cli/src/commands/export/` | ready | 579 | 5 | 58 |
| `packages/cli/src/format.ts` | ready | 84 | 5 | 76 |
| `packages/cloud/src/admin/users/` | caution | 339 | 1 | 76 |
| `packages/cloud/src/runtime/node/ai-relay/` | caution | 86 | 1 | 76 |
| `packages/core/src/ai/` | ready | 671 | 0 | 86 |
| `packages/core/src/tools/styles/archetypes/` | ready | 679 | 0 | 86 |
| `packages/design-jsx/src/attributes.ts` | ready | 23 | 1 | 90 |
| `packages/design-jsx/src/cooperative.ts` | caution | 33 | 1 | 87 |
| `packages/design-jsx/src/refs.ts` | caution | 33 | 3 | 87 |
| `packages/dom-css/src/runtime/headless/` | caution | 476 | 2 | 46 |
| `packages/fig/src/instance-overrides/occurrence/` | ready | 268 | 10 | 69 |
| `packages/vue/src/i18n/` | keep | 424 | 44 | 59 |
| `packages/vue/src/primitives/PropertyList/` | keep | 308 | 3 | 76 |
| `src/app/ai/providers/sign-in/` | ready | 239 | 10 | 60 |
| `src/app/ai/tools/` | keep | 350 | 5 | 61 |
| `src/app/document/close/` | keep | 291 | 13 | 55 |
| `src/app/document/io/source/` | keep | 555 | 3 | 61 |
| `src/app/editor/design-check/` | keep | 594 | 14 | 57 |
| `src/app/integrations/mcp/stdio/` | ready | 238 | 9 | 57 |
| `src/app/tabs/open/` | ready | 369 | 16 | 55 |
| `src/components/clipboard/` | keep | 200 | 0 | 74 |
| `src/components/cloud/versions/` | keep | 190 | 0 | 74 |
| `src/components/document/` | keep | 156 | 0 | 70 |
| `src/components/icons/` | keep | 304 | 5 | 74 |
| `src/components/inputs/` | keep | 103 | 0 | 76 |
| `src/components/properties/agent-notes/` | keep | 130 | 0 | 76 |
| `src/components/properties/layout/` | keep | 181 | 0 | 76 |
| `src/components/settings/cloud/` | keep | 202 | 0 | 74 |
| `src/components/ui/button/` | keep | 240 | 2 | 75 |
| `src/theme/collapsible/` | ready | 16 | 0 | 92 |
| `tools/checks/package-quality/src/timing.ts` | caution | 19 | 1 | 91 |
| `tools/ci/policy/src/commit-attribution.ts` | ready | 29 | 2 | 88 |
| `tools/release/release-packages/src/release-notes.ts` | ready | 20 | 1 | 89 |
| `packages/cli/src/library/` | caution | 136 | 1 | 73 |
| `packages/cloud/src/server/invitations/` | caution | 82 | 2 | 73 |
| `packages/cloud/src/server/sharing/invitations/` | caution | 298 | 1 | 73 |
| `packages/core/src/io/formats/fig/` | caution | 275 | 8 | 58 |
| `packages/mcp/src/transport/` | ready | 324 | 20 | 57 |
| `packages/web-capture/src/urls.ts` | ready | 21 | 2 | 89 |
| `src/app/ai/agents/acp/session/` | keep | 457 | 17 | 56 |
| `src/app/ai/chat/pins/` | keep | 413 | 18 | 54 |
| `src/app/ai/providers/bedrock/` | ready | 246 | 8 | 55 |
| `src/app/browser/node/` | ready | 553 | 16 | 57 |
| `src/app/collab/room/` | caution | 333 | 11 | 47 |
| `src/app/editor/clipboard/` | ready | 346 | 20 | 55 |
| `src/app/i18n/` | ready | 101 | 6 | 58 |
| `src/components/canvas/links/` | keep | 204 | 0 | 73 |
| `src/components/home/drafts/` | keep | 234 | 0 | 71 |
| `src/components/properties/component-properties/slot/` | keep | 248 | 0 | 72 |
| `src/components/shortcuts/` | keep | 285 | 0 | 74 |
| `src/components/ui/menu/` | keep | 132 | 4 | 74 |
| `tools/checks/package-quality/src/smoke/` | caution | 546 | 11 | 68 |
| `tools/ci/policy/src/verified-tree/` | ready | 99 | 3 | 73 |
| `tools/release/release-packages/src/version.ts` | ready | 13 | 2 | 90 |
| `packages/cloud/src/server/sharing/capabilities/` | caution | 305 | 1 | 71 |
| `packages/vue/src/controls/binding-provider/` | keep | 435 | 15 | 54 |
| `src/app/ai/chat/compaction/` | keep | 513 | 20 | 50 |
| `src/app/ai/chat/submission/` | keep | 458 | 11 | 55 |
| `src/app/ai/reply/` | keep | 595 | 35 | 51 |
| `src/app/ai/review/` | keep | 322 | 11 | 55 |
| `src/app/ai/skills/builtin/design-system/scripts/` | ready | 372 | 0 | 57 |
| `src/app/automation/mcp/clients/` | caution | 548 | 8 | 47 |
| `src/app/editor/icons/` | caution | 44 | 1 | 81 |
| `src/app/editor/vector/` | ready | 890 | 12 | 63 |
| `src/app/window/` | keep | 210 | 14 | 51 |
| `src/components/cloud/status/` | keep | 210 | 0 | 72 |
| `src/components/cloud/workspace/` | keep | 348 | 0 | 70 |
| `src/components/editor/` | keep | 382 | 1 | 71 |
| `src/components/home/recent/` | keep | 166 | 0 | 71 |
| `src/components/libraries/review/` | keep | 183 | 0 | 69 |
| `src/components/properties/component-properties/behaviour/` | keep | 362 | 1 | 70 |
| `src/components/shader-mode/` | keep | 190 | 0 | 72 |
| `src/components/ui/collapsible/` | keep | 83 | 0 | 71 |
| `packages/cloud/src/server/collaboration/` | caution | 284 | 4 | 68 |
| `packages/cloud/src/server/rate-limit/` | ready | 317 | 10 | 53 |
| `packages/core/src/editor/text/` | caution | 687 | 14 | 61 |
| `packages/core/src/io/formats/mermaid/` | ready | 402 | 5 | 61 |
| `packages/core/src/pairdraw-api/` | caution | 794 | 31 | 64 |
| `packages/vue/src/editor/viewport-kind/` | keep | 14 | 1 | 85 |
| `packages/vue/src/index.ts` | ready | 1 | 0 | 89 |
| `packages/vue/src/shared/input/vector/` | ready | 799 | 19 | 60 |
| `src/app/ai/agents/acp/auth/` | ready | 283 | 10 | 54 |
| `src/app/shell/` | keep | 440 | 19 | 53 |
| `src/components/browser/` | keep | 282 | 0 | 67 |
| `src/components/cloud/share/` | keep | 366 | 0 | 70 |
| `src/components/recovery/` | keep | 252 | 0 | 67 |
| `src/components/settings/plugins/` | keep | 198 | 0 | 70 |
| `src/components/ui/` | ready | 3 | 0 | 89 |
| `src/components/ui/table/` | keep | 232 | 2 | 69 |
| `src/components/voice-call/` | keep | 257 | 1 | 69 |
| `tools/generate/demo/src/shaders/` | caution | 143 | 1 | 66 |
| `tools/release/package-artifacts/src/manifest/` | ready | 197 | 5 | 62 |
| `packages/cloud/src/runtime/node/` | caution | 500 | 9 | 51 |
| `packages/cloud/src/runtime/s3/` | caution | 229 | 1 | 67 |
| `packages/cloud/src/server/profiles/` | caution | 335 | 5 | 67 |
| `packages/core/src/lint/rules/` | ready | 916 | 0 | 57 |
| `packages/core/src/rpc/` | caution | 796 | 1 | 53 |
| `packages/mermaid/src/flowchart/` | caution | 494 | 4 | 61 |
| `packages/vue/src/controls/icon/` | keep | 241 | 2 | 64 |
| `packages/vue/src/i18n/messages/cloud/` | ready | 843 | 0 | 77 |
| `src/app/automation/companion/` | keep | 303 | 5 | 52 |
| `src/app/cloud/rooms/` | keep | 563 | 16 | 50 |
| `src/app/cloud/sharing/` | keep | 545 | 22 | 51 |
| `src/app/integrations/storage/cloud/` | caution | 471 | 10 | 49 |
| `src/app/tauri/` | ready | 287 | 13 | 52 |
| `src/components/cloud/connect/` | keep | 406 | 0 | 67 |
| `src/components/home/document/` | keep | 368 | 2 | 66 |
| `src/components/properties/browser-node/` | keep | 278 | 0 | 68 |
| `src/components/slides/` | keep | 302 | 0 | 66 |
| `src/components/toolbar/` | keep | 463 | 3 | 67 |
| `tools/dev/navigation-benchmark/src/cli.ts` | ready | 202 | 0 | 67 |
| `packages/cloud/src/server/account/` | caution | 354 | 2 | 66 |
| `packages/core/src/editor/components/authoring/` | caution | 603 | 12 | 70 |
| `packages/design-jsx/src/render.ts` | blocked | 223 | 2 | 57 |
| `src/app/ai/chat/references/` | caution | 355 | 25 | 43 |
| `src/app/cloud/connect/` | keep | 266 | 13 | 65 |
| `src/app/embed/` | keep | 662 | 7 | 58 |
| `src/components/collab-room/` | keep | 260 | 2 | 64 |
| `src/components/color-picker-panel/` | keep | 374 | 4 | 64 |
| `src/components/properties/binding/` | keep | 255 | 0 | 65 |
| `src/components/settings/models/` | keep | 442 | 1 | 63 |
| `src/components/ui/overlay/` | keep | 216 | 6 | 64 |
| `src/components/ui/toggle/` | keep | 135 | 0 | 64 |
| `src/views/` | keep | 268 | 0 | 66 |
| `tools/generate/demo/src/document/` | keep | 545 | 12 | 64 |
| `packages/cli/src/agent/` | caution | 469 | 12 | 44 |
| `packages/cloud/src/server/db/migrations/` | caution | 1147 | 61 | 55 |
| `packages/core/src/io/formats/design-tokens/plan/` | caution | 723 | 5 | 64 |
| `src/app/ai/chat/trace/` | caution | 297 | 6 | 47 |
| `src/app/collab/transport/` | caution | 530 | 5 | 43 |
| `src/app/integrations/storage/` | caution | 400 | 21 | 48 |
| `src/app/shell/updater/` | keep | 439 | 12 | 47 |
| `src/components/chat/turn/` | keep | 321 | 0 | 62 |
| `src/components/libraries/` | keep | 477 | 2 | 63 |
| `src/components/ui/dialog/` | keep | 280 | 1 | 63 |
| `packages/cli/src/check/` | caution | 796 | 14 | 42 |
| `packages/cloud/src/admin/enrollment/` | ready | 361 | 4 | 61 |
| `packages/cloud/src/server/` | ready | 748 | 6 | 56 |
| `packages/core/src/io/formats/pen/` | caution | 332 | 4 | 58 |
| `packages/vue/src/controls/typography/` | keep | 768 | 8 | 46 |
| `src/app/ai/models/settings/profile-editor/` | keep | 873 | 12 | 56 |
| `src/app/ai/providers/chatgpt/` | caution | 461 | 16 | 45 |
| `src/app/ai/skills/sources/` | caution | 369 | 11 | 46 |
| `src/app/integrations/mcp/client/` | caution | 547 | 10 | 39 |
| `src/components/assets-panel/` | keep | 364 | 1 | 58 |
| `src/components/properties/component-properties/` | keep | 607 | 1 | 69 |
| `src/components/settings/provider/` | keep | 488 | 0 | 61 |
| `src/theme/` | ready | 745 | 0 | 70 |
| `tools/checks/test-types/src/index.ts` | ready | 49 | 0 | 76 |
| `packages/cloud/src/ai-relay/` | caution | 486 | 9 | 39 |
| `packages/cloud/src/client/auth/` | ready | 247 | 10 | 60 |
| `packages/core/src/editor/components/` | caution | 657 | 14 | 63 |
| `packages/core/src/io/formats/pptx/` | caution | 773 | 24 | 49 |
| `packages/core/src/io/formats/video/` | caution | 609 | 16 | 48 |
| `packages/scene-graph/src/graph.ts` | caution | 894 | 1 | 43 |
| `src/app/ai/tools/changes/` | keep | 668 | 20 | 46 |
| `src/app/code/script/` | caution | 569 | 16 | 38 |
| `src/app/editor/vectorize/` | keep | 466 | 15 | 43 |
| `src/app/integrations/mcp/` | keep | 570 | 24 | 43 |
| `src/app/settings/preferences/` | keep | 641 | 36 | 51 |
| `src/components/collab-panel/` | keep | 318 | 2 | 59 |
| `src/components/ui/panel/` | keep | 311 | 0 | 57 |
| `src/app/recent-files/` | keep | 364 | 22 | 40 |
| `src/app/storage/local-store/` | caution | 482 | 10 | 41 |
| `src/components/chat/context/` | keep | 472 | 0 | 56 |
| `packages/cloud/src/server/policy/` | ready | 538 | 11 | 54 |
| `packages/core/src/layout/arrange/` | caution | 866 | 8 | 38 |
| `src/components/design-check/` | keep | 667 | 4 | 64 |
| `tools/checks/lint/src/rules/vue/` | ready | 730 | 0 | 61 |
| `tools/generate/demo/src/document/chapters/` | ready | 692 | 12 | 64 |
| `packages/cloud/src/server/db/` | caution | 572 | 5 | 54 |
| `packages/core/src/editor/components/variants/` | caution | 1069 | 33 | 58 |
| `packages/core/src/tools/describe/` | caution | 1145 | 11 | 38 |
| `packages/dom-css/src/export/storybook/` | caution | 1147 | 10 | 40 |
| `src/components/fill-picker/` | keep | 545 | 1 | 53 |
| `src/components/fill-picker/shader/` | keep | 552 | 0 | 52 |
| `src/components/settings/mcp/` | keep | 1191 | 2 | 48 |
| `tools/checks/architecture/src/steiger-rules/` | caution | 1013 | 15 | 37 |
| `packages/core/src/tools/create/` | caution | 1164 | 3 | 46 |
| `packages/vue/src/canvas/text-edit/` | keep | 953 | 17 | 46 |
| `packages/vue/src/controls/shader/` | caution | 894 | 19 | 45 |
| `src/app/document/export/` | keep | 406 | 12 | 32 |
| `packages/cli/src/commands/analyze/` | ready | 614 | 0 | 56 |
| `packages/cloud/src/server/config/` | caution | 737 | 7 | 59 |
| `packages/cloud/src/server/email/` | caution | 411 | 6 | 48 |
| `packages/core/src/kiwi/fig/session/` | caution | 677 | 27 | 38 |
| `packages/design-jsx/src/renderer.ts` | caution | 646 | 5 | 49 |
| `src/app/comments/` | keep | 684 | 13 | 38 |
| `src/components/LayerTree/` | keep | 520 | 5 | 47 |
| `src/components/chat/composer/` | keep | 362 | 6 | 48 |
| `src/components/cloud-portal/console/` | keep | 1031 | 0 | 59 |
| `packages/core/src/editor/shapes/` | caution | 784 | 7 | 55 |
| `packages/vue/src/canvas/surface/shader/` | keep | 888 | 14 | 36 |
| `src/app/libraries/` | keep | 984 | 15 | 33 |
| `src/components/cloud-portal/sections/` | keep | 616 | 4 | 56 |
| `src/components/ui/input/` | keep | 502 | 1 | 47 |
| `tools/release/release-packages/src/changelog/` | caution | 403 | 9 | 34 |
| `packages/cloud/src/server/documents/versions/` | caution | 582 | 6 | 46 |
| `packages/vue/src/editor/commands/` | keep | 1070 | 11 | 40 |
| `packages/vue/src/primitives/LayerTree/` | keep | 732 | 11 | 35 |
| `src/components/home/` | keep | 490 | 0 | 44 |
| `src/components/home/cloud/` | keep | 550 | 0 | 44 |
| `src/components/ui/feedback/` | keep | 600 | 2 | 55 |
| `packages/vue/src/primitives/BindableValue/` | keep | 415 | 3 | 36 |
| `src/app/cloud-portal/` | keep | 675 | 26 | 38 |
| `src/app/cloud/sessions/` | keep | 633 | 25 | 35 |
| `src/app/code/` | keep | 609 | 16 | 31 |
| `src/app/editor/fonts/` | keep | 514 | 18 | 24 |
| `src/app/home/` | keep | 390 | 15 | 29 |
| `src/app/tabs/` | keep | 808 | 39 | 37 |
| `packages/cloud/src/server/cleanup/` | caution | 704 | 8 | 46 |
| `packages/core/src/io/` | caution | 1173 | 5 | 27 |
| `packages/web-capture/src/capturer/` | caution | 729 | 10 | 32 |
| `src/app/ai/models/settings/onboarding/` | keep | 1071 | 24 | 34 |
| `src/app/editor/prototype/` | keep | 1492 | 37 | 30 |
| `src/app/presence/` | keep | 1095 | 34 | 32 |
| `packages/cloud/src/server/collaboration/relay/` | caution | 797 | 7 | 41 |
| `packages/scene-graph/src/types.ts` | caution | 1085 | 2 | 49 |
| `src/components/settings/prompts/` | keep | 275 | 1 | 40 |
| `packages/cloud/src/server/sharing/` | caution | 757 | 25 | 32 |
| `packages/cloud/src/client/` | caution | 1163 | 15 | 29 |
| `packages/mcp/src/server/` | caution | 916 | 16 | 27 |
| `packages/vue/src/canvas/surface/` | keep | 1050 | 18 | 30 |
| `src/app/shell/support/` | caution | 873 | 19 | 29 |
| `src/components/cloud-portal/account/` | keep | 684 | 0 | 45 |
| `src/components/comments/` | keep | 756 | 2 | 44 |
| `src/components/presence/` | keep | 459 | 3 | 33 |
| `packages/core/src/editor/structure/` | caution | 1052 | 20 | 30 |
| `src/app/document/recovery/` | keep | 686 | 21 | 26 |
| `src/app/storage/sync/` | keep | 692 | 25 | 27 |
| `packages/core/src/io/formats/pdf/` | blocked | 747 | 15 | 20 |
| `packages/vue/src/primitives/NumberField/` | keep | 617 | 0 | 38 |
| `src/app/ai/skills/` | keep | 503 | 20 | 10 |
| `src/app/ai/transports/` | caution | 1261 | 11 | 20 |
| `src/components/settings/ai-setup/` | keep | 1080 | 1 | 39 |
| `src/app/settings/credentials/` | keep | 835 | 30 | 20 |
| `src/components/chat/tool/` | keep | 603 | 5 | 22 |
| `packages/dom-css/src/export/components/` | caution | 1964 | 44 | 13 |
| `packages/dom-css/src/import/jsx/source/` | caution | 1103 | 28 | 28 |
| `src/components/chat/agent/` | keep | 978 | 2 | 33 |
| `src/components/properties/` | keep | 997 | 1 | 34 |
| `tools/generate/visual-oracles/src/operations/` | caution | 957 | 0 | 30 |
| `src/components/code-editor/layers/` | caution | 981 | 14 | 22 |
| `packages/cloud/src/server/workspaces/` | caution | 836 | 14 | 30 |
| `src/components/code-editor/` | keep | 551 | 7 | 3 |
| `tools/generate/visual-oracles/src/operations/compare/` | caution | 815 | 0 | 21 |
| `packages/mcp/src/tool/` | caution | 1257 | 22 | 12 |
| `tools/checks/lint/src/rules/quality/` | caution | 1293 | 0 | 22 |
| `tools/release/release-packages/src/native/` | caution | 793 | 16 | 23 |
| `packages/cloud/src/server/documents/` | caution | 1493 | 24 | 10 |
| `src/app/browser/` | keep | 833 | 53 | 12 |
| `src/app/collab/` | keep | 1836 | 30 | 0 |
| `src/app/shell/keyboard/` | keep | 1362 | 31 | 9 |
| `packages/core/src/tools/modify/` | caution | 1925 | 4 | 7 |
| `packages/design-jsx/src/export/` | caution | 1812 | 36 | 2 |
| `src/app/ai/models/` | keep | 1246 | 47 | 9 |
| `src/app/diagnostics/` | keep | 1065 | 19 | 0 |
| `src/app/integrations/storage/s3/` | caution | 861 | 23 | 8 |
| `packages/core/src/figma-api/accessors/` | caution | 1797 | 13 | 22 |
| `packages/mcp/src/agents/` | caution | 1147 | 28 | 5 |
| `src/app/ai/chat/history/` | keep | 1098 | 21 | 6 |
| `src/app/document/io/` | keep | 1172 | 38 | 7 |
| `src/components/ui/select/` | keep | 699 | 1 | 22 |
| `tools/checks/lint/src/rules/` | caution | 1639 | 0 | 19 |
| `packages/dom-css/src/export/` | caution | 2041 | 41 | 0 |
| `packages/dom-css/src/import/` | caution | 2116 | 32 | 0 |
| `packages/mermaid/src/upstream/` | caution | 1095 | 7 | 14 |
| `packages/vue/src/shared/input/` | keep | 2502 | 52 | 0 |
| `src/app/editor/image-ai/` | keep | 1320 | 50 | 4 |
| `packages/cli/src/commands/` | caution | 2462 | 1 | 0 |
| `packages/cloud/src/contract/` | caution | 1644 | 65 | 0 |
| `src/app/ai/chat/` | keep | 1668 | 69 | 0 |
| `src/app/automation/bridge/` | caution | 1899 | 52 | 0 |
| `src/app/automation/mcp/` | keep | 1116 | 23 | 0 |
| `src/app/editor/tokens/` | keep | 1157 | 51 | 0 |
| `src/components/` | keep | 1222 | 0 | 17 |
| `packages/cloud/src/server/auth/` | caution | 1213 | 15 | 0 |
| `src/app/ai/agents/setup/` | keep | 1812 | 39 | 0 |
| `src/app/ai/skills/builtin/brand/scripts/` | caution | 1046 | 7 | 12 |
| `src/app/shell/menu/` | keep | 1757 | 39 | 0 |
| `src/components/chat/` | keep | 2445 | 0 | 0 |
| `desktop/src/system/` | caution | 2382 | 0 | 0 |
| `packages/vue/src/i18n/messages/` | caution | 3568 | 0 | 6 |
| `src/components/variables/` | keep | 2284 | 4 | 0 |

421 of these units have no port on purpose (8 blocked, 413 kept in the original), so 633 units are left to port:

- `packages/vue/src/controls/selection-layout/`: keep, UI code: keep in the original language
- `src/app/editor/shader-clock/`: keep, UI code: keep in the original language
- `src/app/editor/links/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/node-preview/`: keep, UI code: keep in the original language
- `src/app/ai/notes/`: keep, UI code: keep in the original language
- `src/app/code/script/sandbox/worker/`: blocked, Uses dynamic code (eval, code built at runtime or computed imports)
- `packages/vue/src/controls/constraints/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/shared-style/`: keep, UI code: keep in the original language
- `packages/vue/src/editor/selection-capabilities/`: keep, UI code: keep in the original language
- `src/app/editor/pages/`: keep, UI code: keep in the original language
- `packages/vue/src/document/export/`: keep, UI code: keep in the original language
- `packages/vue/src/variables/`: keep, UI code: keep in the original language
- `src/app/automation/tool-access/settings/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/node-props/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/stroke/`: keep, UI code: keep in the original language
- `packages/vue/src/primitives/Toolbar/`: keep, UI code: keep in the original language
- `src/app/demo/`: keep, UI code: keep in the original language
- `packages/vue/src/canvas/tools/`: keep, UI code: keep in the original language
- `src/app/ai/prompts/settings/`: keep, UI code: keep in the original language
- `src/app/shell/accent/`: keep, UI code: keep in the original language
- `extensions/vscode/src/sidebar/`: keep, Runs in the editor's extension host: keep in TS
- `packages/vue/src/canvas/guides/`: keep, UI code: keep in the original language
- `packages/vue/src/canvas/pen/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/property-list/`: keep, UI code: keep in the original language
- `src/app/cloud/integration/off/`: keep, UI code: keep in the original language
- `packages/vue/src/canvas/drop/`: keep, UI code: keep in the original language
- `packages/vue/src/canvas/vector-input/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/appearance/`: keep, UI code: keep in the original language
- `src/app/ai/chat/run-location/`: keep, UI code: keep in the original language
- `src/app/ai/chat/usage/`: keep, UI code: keep in the original language
- `src/app/automation/mcp/clients/settings/`: keep, UI code: keep in the original language
- `src/app/editor/panes/`: keep, UI code: keep in the original language
- `src/app/editor/scale/`: keep, UI code: keep in the original language
- `src/app/editor/shader-mode/`: keep, UI code: keep in the original language
- `src/app/settings/validation/`: keep, UI code: keep in the original language
- `src/app/ai/chat/context-window/`: keep, UI code: keep in the original language
- `src/app/ai/explore/`: keep, UI code: keep in the original language
- `src/app/ai/models/settings/`: keep, UI code: keep in the original language
- `src/app/ai/skills/settings/`: keep, UI code: keep in the original language
- `src/app/editor/image-ai/settings/`: keep, UI code: keep in the original language
- `src/app/settings/navigation/`: keep, UI code: keep in the original language
- `packages/vue/src/canvas/eyedropper/`: keep, UI code: keep in the original language
- `packages/vue/src/canvas/labels/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/layout/`: keep, UI code: keep in the original language
- `packages/vue/src/editor/menu-model/`: keep, UI code: keep in the original language
- `src/app/settings/fonts/`: keep, UI code: keep in the original language
- `src/app/usage/settings/`: keep, UI code: keep in the original language
- `packages/vue/src/canvas/auto-layout/`: keep, UI code: keep in the original language
- `packages/vue/src/shared/font-status/`: keep, UI code: keep in the original language
- `src/app/cloud/ai/`: keep, UI code: keep in the original language
- `src/app/cloud/invitations/`: keep, UI code: keep in the original language
- `src/app/code/sandbox/worker/`: blocked, Uses dynamic code (eval, code built at runtime or computed imports)
- `src/app/diagnostics/settings/`: keep, UI code: keep in the original language
- `src/app/settings/credentials/preferences/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/selection-colors/`: keep, UI code: keep in the original language
- `packages/vue/src/primitives/GradientEditor/`: keep, UI code: keep in the original language
- `packages/vue/src/shared/`: keep, UI code: keep in the original language
- `packages/vue/src/shared/input/sticky/`: keep, UI code: keep in the original language
- `packages/vue/src/testing/`: keep, UI code: keep in the original language
- `src/app/ai/attachment/presentation/`: keep, UI code: keep in the original language
- `src/app/editor/canvas/`: keep, UI code: keep in the original language
- `src/app/editor/vectorize/settings/`: keep, UI code: keep in the original language
- `src/app/plugins/pointer/`: keep, UI code: keep in the original language
- `src/app/storage/save-to/`: keep, UI code: keep in the original language
- `src/components/settings/skills/`: keep, UI code: keep in the original language
- `vite/server.ts`: blocked, `vite` has no Rust equivalent
- `extensions/vscode/src/commands/`: keep, Runs in the editor's extension host: keep in TS
- `packages/vue/src/controls/component-props/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/connector/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/position/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/shape-with-text/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/variants/`: keep, UI code: keep in the original language
- `packages/vue/src/editor/selection-state/`: keep, UI code: keep in the original language
- `src/app/ai/providers/pairdraw/`: keep, UI code: keep in the original language
- `src/app/document/export/video/`: keep, UI code: keep in the original language
- `src/app/integrations/storage/settings/`: keep, UI code: keep in the original language
- `src/components/cloud/integration/`: keep, UI code: keep in the original language
- `src/components/properties/script/`: keep, UI code: keep in the original language
- `src/components/properties/shader-effect/`: keep, UI code: keep in the original language
- `extensions/vscode/src/extension.ts`: keep, Runs in the editor's extension host: keep in TS
- `extensions/vscode/src/host.ts`: keep, Runs in the editor's extension host: keep in TS
- `packages/vue/src/controls/undo-batch/`: keep, UI code: keep in the original language
- `src/app/code/layers/`: keep, UI code: keep in the original language
- `src/app/editor/active-store/`: keep, UI code: keep in the original language
- `src/app/shell/support/boot/`: keep, UI code: keep in the original language
- `src/components/chat/transcript/`: keep, UI code: keep in the original language
- `src/components/cloud-portal/auth/`: keep, UI code: keep in the original language
- `src/components/fonts/`: keep, UI code: keep in the original language
- `src/components/properties/component-properties/variant/`: keep, UI code: keep in the original language
- `src/components/properties/layout/alignment/`: keep, UI code: keep in the original language
- `src/components/properties/layout/guides/`: keep, UI code: keep in the original language
- `src/components/properties/variable-modes/`: keep, UI code: keep in the original language
- `tools/generate/demo/src/document/player/`: keep, UI code: keep in the original language
- `packages/vue/src/canvas/islands/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/sticky/`: keep, UI code: keep in the original language
- `packages/vue/src/lifecycle/retention/`: keep, UI code: keep in the original language
- `packages/vue/src/primitives/FontPicker/`: keep, UI code: keep in the original language
- `packages/vue/src/shared/drag/`: keep, UI code: keep in the original language
- `src/app/cloud/versions/`: keep, UI code: keep in the original language
- `src/app/collab/voice/`: keep, UI code: keep in the original language
- `src/app/editor/variations/`: keep, UI code: keep in the original language
- `src/components/chat/failure/`: keep, UI code: keep in the original language
- `src/components/properties/constraints/`: keep, UI code: keep in the original language
- `src/components/properties/layout/flex/`: keep, UI code: keep in the original language
- `tools/checks/cloud-off/src/index.ts`: blocked, `vite` has no Rust equivalent
- `packages/vue/src/canvas/pointer/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/variable-binding/`: keep, UI code: keep in the original language
- `packages/vue/src/primitives/Fill/`: keep, UI code: keep in the original language
- `packages/vue/src/primitives/PageList/`: keep, UI code: keep in the original language
- `src/app/automation/webmcp/`: keep, UI code: keep in the original language
- `src/app/shell/motion/`: keep, UI code: keep in the original language
- `src/components/canvas/labels/`: keep, UI code: keep in the original language
- `src/components/chat/review/`: keep, UI code: keep in the original language
- `src/components/photo-picker/`: keep, UI code: keep in the original language
- `src/components/properties/blend-mode/`: keep, UI code: keep in the original language
- `src/components/properties/layout/grid/`: keep, UI code: keep in the original language
- `src/components/properties/prototype/`: keep, UI code: keep in the original language
- `src/components/settings/storage/`: keep, UI code: keep in the original language
- `packages/cloud/src/email/templates/`: keep, UI code: keep in the original language
- `packages/vue/src/canvas/links/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/color-model/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/effects/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/okhcl/`: keep, UI code: keep in the original language
- `packages/vue/src/editor/context/`: keep, UI code: keep in the original language
- `packages/vue/src/internal/scene-computed/`: keep, UI code: keep in the original language
- `packages/vue/src/primitives/SegmentedControl/`: keep, UI code: keep in the original language
- `packages/vue/src/primitives/TypographyControls/`: keep, UI code: keep in the original language
- `src/app/editor/statuses/`: keep, UI code: keep in the original language
- `src/app/plugins/`: keep, UI code: keep in the original language
- `src/app/settings/`: keep, UI code: keep in the original language
- `src/app/settings/media/`: keep, UI code: keep in the original language
- `src/app/shell/notifications/`: keep, UI code: keep in the original language
- `src/cloud/`: keep, UI code: keep in the original language
- `src/components/chat/stories/`: keep, UI code: keep in the original language
- `src/components/cloud/account/`: keep, UI code: keep in the original language
- `src/components/properties/arc/`: keep, UI code: keep in the original language
- `src/components/properties/component-properties/instance-update/`: keep, UI code: keep in the original language
- `src/components/properties/effects/`: keep, UI code: keep in the original language
- `src/components/properties/layout/size/`: keep, UI code: keep in the original language
- `src/components/properties/paint/`: keep, UI code: keep in the original language
- `src/components/properties/variations/`: keep, UI code: keep in the original language
- `src/components/settings/`: keep, UI code: keep in the original language
- `src/components/settings/media/`: keep, UI code: keep in the original language
- `src/components/settings/provider-select/`: keep, UI code: keep in the original language
- `src/components/settings/tool-access/`: keep, UI code: keep in the original language
- `packages/vue/src/primitives/AppearanceControls/`: keep, UI code: keep in the original language
- `packages/vue/src/primitives/ChannelSlider/`: keep, UI code: keep in the original language
- `packages/vue/src/primitives/LayoutControls/`: keep, UI code: keep in the original language
- `packages/vue/src/primitives/PositionControls/`: keep, UI code: keep in the original language
- `src/app/cloud/documents/`: keep, UI code: keep in the original language
- `src/app/editor/canvas/menu/`: keep, UI code: keep in the original language
- `src/components/chat/input/`: keep, UI code: keep in the original language
- `src/components/figjam/`: keep, UI code: keep in the original language
- `src/components/font-picker/`: keep, UI code: keep in the original language
- `src/components/image-ai/`: keep, UI code: keep in the original language
- `src/components/layers/`: keep, UI code: keep in the original language
- `src/components/properties/component-properties/instance-swap/`: keep, UI code: keep in the original language
- `src/components/properties/design-memory/`: keep, UI code: keep in the original language
- `src/components/properties/selection/`: keep, UI code: keep in the original language
- `src/components/properties/shared-style/`: keep, UI code: keep in the original language
- `src/components/properties/status/`: keep, UI code: keep in the original language
- `src/components/properties/stroke/`: keep, UI code: keep in the original language
- `src/components/selection/`: keep, UI code: keep in the original language
- `src/components/settings/chat/`: keep, UI code: keep in the original language
- `src/components/settings/fonts/`: keep, UI code: keep in the original language
- `extensions/vscode/src/fig/`: keep, Runs in the editor's extension host: keep in TS
- `packages/vue/example/src/`: keep, UI code: keep in the original language
- `packages/vue/src/canvas/overlays/`: keep, UI code: keep in the original language
- `packages/vue/src/primitives/ConstraintsControl/`: keep, UI code: keep in the original language
- `packages/vue/src/shared/input/pan/`: keep, UI code: keep in the original language
- `src/app/editor/clipboard/paste/`: keep, UI code: keep in the original language
- `src/app/editor/preparation/`: keep, UI code: keep in the original language
- `src/components/chat/attachment/`: keep, UI code: keep in the original language
- `src/components/cloud-portal/layout/`: keep, UI code: keep in the original language
- `src/components/cloud-portal/table/`: keep, UI code: keep in the original language
- `src/components/cloud/conflict/`: keep, UI code: keep in the original language
- `src/components/design-memory/`: keep, UI code: keep in the original language
- `src/components/home/sidebar/`: keep, UI code: keep in the original language
- `src/components/mobile-hud/`: keep, UI code: keep in the original language
- `src/components/properties/connector/`: keep, UI code: keep in the original language
- `src/components/properties/frame-presets/`: keep, UI code: keep in the original language
- `src/components/properties/item-list/`: keep, UI code: keep in the original language
- `src/components/properties/layout/padding/`: keep, UI code: keep in the original language
- `src/components/shell/`: keep, UI code: keep in the original language
- `extensions/vscode/src/vscode-host.ts`: keep, Runs in the editor's extension host: keep in TS
- `packages/vue/src/canvas/islands/controls/`: keep, UI code: keep in the original language
- `packages/vue/src/canvas/statuses/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/document-colors/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/mask/`: keep, UI code: keep in the original language
- `packages/vue/src/document/workspace/`: keep, UI code: keep in the original language
- `packages/vue/src/primitives/PropertyGrid/`: keep, UI code: keep in the original language
- `src/app/document/drafts/`: keep, UI code: keep in the original language
- `src/app/editor/photos/`: keep, UI code: keep in the original language
- `src/app/slides/`: keep, UI code: keep in the original language
- `src/boot.ts`: keep, UI code: keep in the original language
- `src/components/brand/`: keep, UI code: keep in the original language
- `src/components/canvas/`: keep, UI code: keep in the original language
- `src/components/chat/reference/`: keep, UI code: keep in the original language
- `src/components/chat/usage/`: keep, UI code: keep in the original language
- `src/components/cloud-portal/`: keep, UI code: keep in the original language
- `src/components/commands/`: keep, UI code: keep in the original language
- `src/components/home/search/`: keep, UI code: keep in the original language
- `src/components/home/storage/`: keep, UI code: keep in the original language
- `src/components/properties/icon/`: keep, UI code: keep in the original language
- `src/components/properties/shape-with-text/`: keep, UI code: keep in the original language
- `src/components/settings/agents/`: keep, UI code: keep in the original language
- `src/components/settings/diagnostics/`: keep, UI code: keep in the original language
- `src/components/settings/notifications/`: keep, UI code: keep in the original language
- `src/components/ui/drop/`: keep, UI code: keep in the original language
- `src/router.ts`: keep, UI code: keep in the original language
- `src/App.vue`: keep, UI code: keep in the original language
- `src/app/plugins/sandbox/`: keep, UI code: keep in the original language
- `src/components/ColorPicker/`: keep, UI code: keep in the original language
- `src/components/MobileHud/`: keep, UI code: keep in the original language
- `src/components/companion/`: keep, UI code: keep in the original language
- `src/components/embed/`: keep, UI code: keep in the original language
- `src/components/font-status/`: keep, UI code: keep in the original language
- `src/components/preparation/tab/`: keep, UI code: keep in the original language
- `src/components/properties/panel/`: keep, UI code: keep in the original language
- `src/components/properties/scale/`: keep, UI code: keep in the original language
- `src/components/properties/sticky/`: keep, UI code: keep in the original language
- `src/components/properties/text-content/`: keep, UI code: keep in the original language
- `src/components/properties/visibility/`: keep, UI code: keep in the original language
- `src/components/save-to/`: keep, UI code: keep in the original language
- `src/components/settings/credentials/`: keep, UI code: keep in the original language
- `src/components/shapes/`: keep, UI code: keep in the original language
- `src/components/ui/paint/`: keep, UI code: keep in the original language
- `src/components/ui/tabs/`: keep, UI code: keep in the original language
- `src/components/updater/`: keep, UI code: keep in the original language
- `src/updater.ts`: keep, UI code: keep in the original language
- `packages/vue/src/canvas/`: keep, UI code: keep in the original language
- `packages/vue/src/editor/events/`: keep, UI code: keep in the original language
- `packages/vue/src/internal/`: keep, UI code: keep in the original language
- `packages/vue/src/primitives/CommandPalette/`: keep, UI code: keep in the original language
- `src/app/ai/models/catalog/`: keep, UI code: keep in the original language
- `src/app/cloud/servers/`: keep, UI code: keep in the original language
- `src/app/cloud/workspaces/`: keep, UI code: keep in the original language
- `src/app/integrations/mcp/settings/`: keep, UI code: keep in the original language
- `src/app/libraries/publish/`: keep, UI code: keep in the original language
- `src/components/cloud/`: keep, UI code: keep in the original language
- `src/components/home/design-systems/`: keep, UI code: keep in the original language
- `src/components/icon-picker/`: keep, UI code: keep in the original language
- `src/components/plugins/`: keep, UI code: keep in the original language
- `src/components/preparation/canvas/`: keep, UI code: keep in the original language
- `src/components/properties/typography/`: keep, UI code: keep in the original language
- `src/components/settings/general/`: keep, UI code: keep in the original language
- `src/components/settings/usage/`: keep, UI code: keep in the original language
- `src/components/statuses/`: keep, UI code: keep in the original language
- `src/components/ui/list/`: keep, UI code: keep in the original language
- `src/components/variables/formula-field/`: keep, UI code: keep in the original language
- `vite/boot-splash/`: blocked, `vite` has no Rust equivalent
- `vite/inline-script.ts`: blocked, `vite` has no Rust equivalent
- `packages/vue/src/canvas/context/`: keep, UI code: keep in the original language
- `packages/vue/src/editor/inline-rename/`: keep, UI code: keep in the original language
- `packages/vue/src/primitives/ColorPicker/`: keep, UI code: keep in the original language
- `src/app/ai/agents/acp/`: keep, UI code: keep in the original language
- `src/app/cloud/`: keep, UI code: keep in the original language
- `src/app/editor/session/`: keep, UI code: keep in the original language
- `src/components/markdown/`: keep, UI code: keep in the original language
- `src/components/settings/layout/`: keep, UI code: keep in the original language
- `src/components/ui/binding/`: keep, UI code: keep in the original language
- `src/components/ui/date/`: keep, UI code: keep in the original language
- `src/components/ui/direction/`: keep, UI code: keep in the original language
- `packages/vue/src/primitives/PropertySection/`: keep, UI code: keep in the original language
- `src/app/ai/agents/auto/`: keep, UI code: keep in the original language
- `src/app/ai/preview/`: keep, UI code: keep in the original language
- `src/app/automation/mcp/settings/`: keep, UI code: keep in the original language
- `src/app/document/io/watch/`: keep, UI code: keep in the original language
- `src/app/shell/share/`: keep, UI code: keep in the original language
- `src/components/cloud/invitation/`: keep, UI code: keep in the original language
- `src/components/export/`: keep, UI code: keep in the original language
- `src/components/goodies/`: keep, UI code: keep in the original language
- `src/components/links/`: keep, UI code: keep in the original language
- `src/components/settings/capability/`: keep, UI code: keep in the original language
- `src/components/settings/editor/`: keep, UI code: keep in the original language
- `src/components/settings/toolbar/`: keep, UI code: keep in the original language
- `src/views/cloud/`: keep, UI code: keep in the original language
- `packages/vue/src/i18n/`: keep, UI code: keep in the original language
- `packages/vue/src/primitives/PropertyList/`: keep, UI code: keep in the original language
- `src/app/ai/tools/`: keep, UI code: keep in the original language
- `src/app/document/close/`: keep, UI code: keep in the original language
- `src/app/document/io/source/`: keep, UI code: keep in the original language
- `src/app/editor/design-check/`: keep, UI code: keep in the original language
- `src/components/clipboard/`: keep, UI code: keep in the original language
- `src/components/cloud/versions/`: keep, UI code: keep in the original language
- `src/components/document/`: keep, UI code: keep in the original language
- `src/components/icons/`: keep, UI code: keep in the original language
- `src/components/inputs/`: keep, UI code: keep in the original language
- `src/components/properties/agent-notes/`: keep, UI code: keep in the original language
- `src/components/properties/layout/`: keep, UI code: keep in the original language
- `src/components/settings/cloud/`: keep, UI code: keep in the original language
- `src/components/ui/button/`: keep, UI code: keep in the original language
- `src/app/ai/agents/acp/session/`: keep, UI code: keep in the original language
- `src/app/ai/chat/pins/`: keep, UI code: keep in the original language
- `src/components/canvas/links/`: keep, UI code: keep in the original language
- `src/components/home/drafts/`: keep, UI code: keep in the original language
- `src/components/properties/component-properties/slot/`: keep, UI code: keep in the original language
- `src/components/shortcuts/`: keep, UI code: keep in the original language
- `src/components/ui/menu/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/binding-provider/`: keep, UI code: keep in the original language
- `src/app/ai/chat/compaction/`: keep, UI code: keep in the original language
- `src/app/ai/chat/submission/`: keep, UI code: keep in the original language
- `src/app/ai/reply/`: keep, UI code: keep in the original language
- `src/app/ai/review/`: keep, UI code: keep in the original language
- `src/app/window/`: keep, UI code: keep in the original language
- `src/components/cloud/status/`: keep, UI code: keep in the original language
- `src/components/cloud/workspace/`: keep, UI code: keep in the original language
- `src/components/editor/`: keep, UI code: keep in the original language
- `src/components/home/recent/`: keep, UI code: keep in the original language
- `src/components/libraries/review/`: keep, UI code: keep in the original language
- `src/components/properties/component-properties/behaviour/`: keep, UI code: keep in the original language
- `src/components/shader-mode/`: keep, UI code: keep in the original language
- `src/components/ui/collapsible/`: keep, UI code: keep in the original language
- `packages/vue/src/editor/viewport-kind/`: keep, UI code: keep in the original language
- `src/app/shell/`: keep, UI code: keep in the original language
- `src/components/browser/`: keep, UI code: keep in the original language
- `src/components/cloud/share/`: keep, UI code: keep in the original language
- `src/components/recovery/`: keep, UI code: keep in the original language
- `src/components/settings/plugins/`: keep, UI code: keep in the original language
- `src/components/ui/table/`: keep, UI code: keep in the original language
- `src/components/voice-call/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/icon/`: keep, UI code: keep in the original language
- `src/app/automation/companion/`: keep, UI code: keep in the original language
- `src/app/cloud/rooms/`: keep, UI code: keep in the original language
- `src/app/cloud/sharing/`: keep, UI code: keep in the original language
- `src/components/cloud/connect/`: keep, UI code: keep in the original language
- `src/components/home/document/`: keep, UI code: keep in the original language
- `src/components/properties/browser-node/`: keep, UI code: keep in the original language
- `src/components/slides/`: keep, UI code: keep in the original language
- `src/components/toolbar/`: keep, UI code: keep in the original language
- `packages/design-jsx/src/render.ts`: blocked, Uses dynamic code (eval, code built at runtime or computed imports)
- `src/app/cloud/connect/`: keep, UI code: keep in the original language
- `src/app/embed/`: keep, UI code: keep in the original language
- `src/components/collab-room/`: keep, UI code: keep in the original language
- `src/components/color-picker-panel/`: keep, UI code: keep in the original language
- `src/components/properties/binding/`: keep, UI code: keep in the original language
- `src/components/settings/models/`: keep, UI code: keep in the original language
- `src/components/ui/overlay/`: keep, UI code: keep in the original language
- `src/components/ui/toggle/`: keep, UI code: keep in the original language
- `src/views/`: keep, UI code: keep in the original language
- `tools/generate/demo/src/document/`: keep, UI code: keep in the original language
- `src/app/shell/updater/`: keep, UI code: keep in the original language
- `src/components/chat/turn/`: keep, UI code: keep in the original language
- `src/components/libraries/`: keep, UI code: keep in the original language
- `src/components/ui/dialog/`: keep, UI code: keep in the original language
- `packages/vue/src/controls/typography/`: keep, UI code: keep in the original language
- `src/app/ai/models/settings/profile-editor/`: keep, UI code: keep in the original language
- `src/components/assets-panel/`: keep, UI code: keep in the original language
- `src/components/properties/component-properties/`: keep, UI code: keep in the original language
- `src/components/settings/provider/`: keep, UI code: keep in the original language
- `src/app/ai/tools/changes/`: keep, UI code: keep in the original language
- `src/app/editor/vectorize/`: keep, UI code: keep in the original language
- `src/app/integrations/mcp/`: keep, UI code: keep in the original language
- `src/app/settings/preferences/`: keep, UI code: keep in the original language
- `src/components/collab-panel/`: keep, UI code: keep in the original language
- `src/components/ui/panel/`: keep, UI code: keep in the original language
- `src/app/recent-files/`: keep, UI code: keep in the original language
- `src/components/chat/context/`: keep, UI code: keep in the original language
- `src/components/design-check/`: keep, UI code: keep in the original language
- `src/components/fill-picker/`: keep, UI code: keep in the original language
- `src/components/fill-picker/shader/`: keep, UI code: keep in the original language
- `src/components/settings/mcp/`: keep, UI code: keep in the original language
- `packages/vue/src/canvas/text-edit/`: keep, UI code: keep in the original language
- `src/app/document/export/`: keep, UI code: keep in the original language
- `src/app/comments/`: keep, UI code: keep in the original language
- `src/components/LayerTree/`: keep, UI code: keep in the original language
- `src/components/chat/composer/`: keep, UI code: keep in the original language
- `src/components/cloud-portal/console/`: keep, UI code: keep in the original language
- `packages/vue/src/canvas/surface/shader/`: keep, UI code: keep in the original language
- `src/app/libraries/`: keep, UI code: keep in the original language
- `src/components/cloud-portal/sections/`: keep, UI code: keep in the original language
- `src/components/ui/input/`: keep, UI code: keep in the original language
- `packages/vue/src/editor/commands/`: keep, UI code: keep in the original language
- `packages/vue/src/primitives/LayerTree/`: keep, UI code: keep in the original language
- `src/components/home/`: keep, UI code: keep in the original language
- `src/components/home/cloud/`: keep, UI code: keep in the original language
- `src/components/ui/feedback/`: keep, UI code: keep in the original language
- `packages/vue/src/primitives/BindableValue/`: keep, UI code: keep in the original language
- `src/app/cloud-portal/`: keep, UI code: keep in the original language
- `src/app/cloud/sessions/`: keep, UI code: keep in the original language
- `src/app/code/`: keep, UI code: keep in the original language
- `src/app/editor/fonts/`: keep, UI code: keep in the original language
- `src/app/home/`: keep, UI code: keep in the original language
- `src/app/tabs/`: keep, UI code: keep in the original language
- `src/app/ai/models/settings/onboarding/`: keep, UI code: keep in the original language
- `src/app/editor/prototype/`: keep, UI code: keep in the original language
- `src/app/presence/`: keep, UI code: keep in the original language
- `src/components/settings/prompts/`: keep, UI code: keep in the original language
- `packages/vue/src/canvas/surface/`: keep, UI code: keep in the original language
- `src/components/cloud-portal/account/`: keep, UI code: keep in the original language
- `src/components/comments/`: keep, UI code: keep in the original language
- `src/components/presence/`: keep, UI code: keep in the original language
- `src/app/document/recovery/`: keep, UI code: keep in the original language
- `src/app/storage/sync/`: keep, UI code: keep in the original language
- `packages/core/src/io/formats/pdf/`: blocked, Uses dynamic code (eval, code built at runtime or computed imports)
- `packages/vue/src/primitives/NumberField/`: keep, UI code: keep in the original language
- `src/app/ai/skills/`: keep, UI code: keep in the original language
- `src/components/settings/ai-setup/`: keep, UI code: keep in the original language
- `src/app/settings/credentials/`: keep, UI code: keep in the original language
- `src/components/chat/tool/`: keep, UI code: keep in the original language
- `src/components/chat/agent/`: keep, UI code: keep in the original language
- `src/components/properties/`: keep, UI code: keep in the original language
- `src/components/code-editor/`: keep, UI code: keep in the original language
- `src/app/browser/`: keep, UI code: keep in the original language
- `src/app/collab/`: keep, UI code: keep in the original language
- `src/app/shell/keyboard/`: keep, UI code: keep in the original language
- `src/app/ai/models/`: keep, UI code: keep in the original language
- `src/app/diagnostics/`: keep, UI code: keep in the original language
- `src/app/ai/chat/history/`: keep, UI code: keep in the original language
- `src/app/document/io/`: keep, UI code: keep in the original language
- `src/components/ui/select/`: keep, UI code: keep in the original language
- `packages/vue/src/shared/input/`: keep, UI code: keep in the original language
- `src/app/editor/image-ai/`: keep, UI code: keep in the original language
- `src/app/ai/chat/`: keep, UI code: keep in the original language
- `src/app/automation/mcp/`: keep, UI code: keep in the original language
- `src/app/editor/tokens/`: keep, UI code: keep in the original language
- `src/components/`: keep, UI code: keep in the original language
- `src/app/ai/agents/setup/`: keep, UI code: keep in the original language
- `src/app/shell/menu/`: keep, UI code: keep in the original language
- `src/components/chat/`: keep, UI code: keep in the original language
- `src/components/variables/`: keep, UI code: keep in the original language

Regenerate with `rust-anything map --write`. Commit this file: when the original changes upstream, the next map marks every port whose recording it outdated.
