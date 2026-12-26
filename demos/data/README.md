# Elevation samples

Contour Lab embeds two 500 × 350 elevation rasters. Rows run north to south and columns run west to east. Each sample is an unsigned byte. Convert to metres with `base + step * sample`.

## Stonington, Maine

`stonington.bin` contains coastal terrain and seabed elevations relative to NAVD88. Zero can differ from local mean sea level. The base is −48 m and the step is 0.4 m.

Use [NOAA tile ncei19_n44x25_w068x75_2021v1](https://noaa-nos-coastal-lidar-pds.s3.amazonaws.com/dem/NCEI_ninth_Topobathy_2014_8483/MA_NH_ME/ncei19_n44x25_w068x75_2021v1.tif). Project each source pixel centre into Web Mercator at zoom 13. The crop begins at pixel (226, 154) in tile (2532, 2973) using 256-pixel tiles. Average the elevations in each output pixel, then round `(metres + 48) / 0.4` to the nearest integer. All 175,000 output pixels have observations. The extract is for illustration only.

Cooperative Institute for Research in Environmental Sciences (CIRES), University of Colorado Boulder, 2014. [Continuously Updated Digital Elevation Model (CUDEM), 1/9 arc-second bathymetric-topographic tiles](https://doi.org/10.25921/ds9v-ky35), Stonington subset, 2021v1. NOAA National Centers for Environmental Information. Accessed 2026-12-24.

## San Juan River, Utah

`goosenecks.bin` contains terrain at the Goosenecks. The base is 1180 m and the step is 2 m. Start at zoom 13, tile (1593, 3183). Join adjacent 256 × 256 Terrarium tiles east and south until they cover the crop starting at pixel (166, 8). Use `https://s3.amazonaws.com/elevation-tiles-prod/terrarium/13/{x}/{y}.png`. Decode each pixel as `256 * red + green + blue / 256 - 32768` metres and round `(metres - 1180) / 2` to the nearest integer.

Mapzen Terrain Tiles accessed 2026-12-24 via the [Registry of Open Data on AWS](https://registry.opendata.aws/terrain-tiles/). See [source attribution](https://github.com/tilezen/joerd/blob/master/docs/attribution.md).

United States 3DEP (formerly NED) and global GMTED2010 and SRTM terrain data courtesy of the U.S. Geological Survey. Global ETOPO1 terrain data provided by the U.S. National Oceanic and Atmospheric Administration.

## Interpreting the controls

The water surface is horizontal. The maps flood all terrain below it, including isolated depressions. Depth is the water level minus the ground elevation. Utah shows hypothetical flood depth above the terrain model. It has no measured riverbed depths. The Maine data includes the seabed.

**Absolute** keeps land bands at fixed elevations. **Relative** sets the land scale to zero at the current water surface. Both use the same terrain, shoreline and depth scale.

**Erosion** applies one illustrative [stream-power](https://landlab.readthedocs.io/en/latest/teaching/geomorphology_exercises/channels_streampower_notebooks/stream_power_channels_class_notebook.html) step to the original terrain. Each cell routes runoff downhill in proportion to slope. Incision increases with slope and the square root of contributing area. The drainage network, survey edges and original seabed stay fixed. The slider controls strength in arbitrary units. It does not predict erosion rates or elapsed years. Return it to zero to restore the source elevations.
