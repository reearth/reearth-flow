<?xml version="1.0" encoding="UTF-8"?>
<!--
  A wall with a hole and a piece of furniture share one image, and the roof carries a material.
  Texture coordinates change under a v flip, and every value is a binary fraction so the round trip writes it back exactly.
-->
<core:CityModel xmlns:core="http://www.opengis.net/citygml/3.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:bldg="http://www.opengis.net/citygml/building/3.0" xmlns:con="http://www.opengis.net/citygml/construction/3.0" xmlns:frn="http://www.opengis.net/citygml/cityfurniture/3.0" xmlns:app="http://www.opengis.net/citygml/appearance/3.0" xmlns:xlink="http://www.w3.org/1999/xlink">
<gml:boundedBy><gml:Envelope srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
<gml:lowerCorner>35.699800 139.800000 0</gml:lowerCorner><gml:upperCorner>35.701000 139.801000 10</gml:upperCorner>
</gml:Envelope></gml:boundedBy>

<core:cityObjectMember>
<bldg:Building gml:id="B1">
<gml:name>textured building</gml:name>
<core:boundary><con:WallSurface gml:id="WS1"><core:lod2MultiSurface><gml:MultiSurface><gml:surfaceMember><gml:Polygon gml:id="P_WALL"><gml:exterior><gml:LinearRing gml:id="R_WALL_E"><gml:posList>35.700000 139.800000 0 35.700000 139.801000 0 35.700000 139.801000 10 35.700000 139.800000 10 35.700000 139.800000 0</gml:posList></gml:LinearRing></gml:exterior><gml:interior><gml:LinearRing gml:id="R_WALL_I"><gml:posList>35.700000 139.800400 3 35.700000 139.800400 6 35.700000 139.800600 6 35.700000 139.800600 3 35.700000 139.800400 3</gml:posList></gml:LinearRing></gml:interior></gml:Polygon></gml:surfaceMember></gml:MultiSurface></core:lod2MultiSurface></con:WallSurface></core:boundary>
<core:boundary><con:RoofSurface gml:id="RS1"><core:lod2MultiSurface><gml:MultiSurface><gml:surfaceMember><gml:Polygon gml:id="P_ROOF"><gml:exterior><gml:LinearRing gml:id="R_ROOF_E"><gml:posList>35.700000 139.800000 10 35.700000 139.801000 10 35.701000 139.801000 10 35.701000 139.800000 10 35.700000 139.800000 10</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember></gml:MultiSurface></core:lod2MultiSurface></con:RoofSurface></core:boundary>
</bldg:Building>
</core:cityObjectMember>

<core:cityObjectMember>
<frn:CityFurniture gml:id="F1">
<gml:name>textured bench</gml:name>
<core:lod2MultiSurface><gml:MultiSurface><gml:surfaceMember><gml:Polygon gml:id="P_BENCH"><gml:exterior><gml:LinearRing gml:id="R_BENCH_E"><gml:posList>35.699800 139.800200 0 35.699800 139.800400 0 35.699800 139.800400 1 35.699800 139.800200 1 35.699800 139.800200 0</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember></gml:MultiSurface></core:lod2MultiSurface>
</frn:CityFurniture>
</core:cityObjectMember>

<core:appearanceMember>
<app:Appearance>
<app:theme>rgbTexture</app:theme>
<app:surfaceData>
<app:X3DMaterial>
<app:ambientIntensity>0.5</app:ambientIntensity>
<app:diffuseColor>0.75 0.25 0.125</app:diffuseColor>
<app:specularColor>0.125 0.125 0.125</app:specularColor>
<app:target>#P_ROOF</app:target>
</app:X3DMaterial>
</app:surfaceData>
<app:surfaceData>
<app:ParameterizedTexture>
<app:imageURI>wall.png</app:imageURI>
<app:mimeType>image/png</app:mimeType>
<app:textureParameterization>
<app:TextureAssociation>
<app:target>#P_WALL</app:target>
<app:textureParameterization>
<app:TexCoordList>
<app:textureCoordinates>0 0 1 0 1 1 0 1 0 0</app:textureCoordinates>
<app:textureCoordinates>0.375 0.25 0.375 0.75 0.625 0.75 0.625 0.25 0.375 0.25</app:textureCoordinates>
<app:ring>#R_WALL_E</app:ring>
<app:ring>#R_WALL_I</app:ring>
</app:TexCoordList>
</app:textureParameterization>
</app:TextureAssociation>
</app:textureParameterization>
<app:textureParameterization>
<app:TextureAssociation>
<app:target>#P_BENCH</app:target>
<app:textureParameterization>
<app:TexCoordList>
<app:textureCoordinates>0 0 0.5 0 0.5 0.25 0 0.25 0 0</app:textureCoordinates>
<app:ring>#R_BENCH_E</app:ring>
</app:TexCoordList>
</app:textureParameterization>
</app:TextureAssociation>
</app:textureParameterization>
</app:ParameterizedTexture>
</app:surfaceData>
</app:Appearance>
</core:appearanceMember>
</core:CityModel>
