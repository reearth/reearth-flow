<?xml version="1.0" encoding="UTF-8"?>
<core:CityModel xmlns:core="http://www.opengis.net/citygml/3.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:bldg="http://www.opengis.net/citygml/building/3.0" xmlns:tran="http://www.opengis.net/citygml/transportation/3.0" xmlns:brid="http://www.opengis.net/citygml/bridge/3.0" xmlns:tun="http://www.opengis.net/citygml/tunnel/3.0" xmlns:wtr="http://www.opengis.net/citygml/waterbody/3.0" xmlns:luse="http://www.opengis.net/citygml/landuse/3.0" xmlns:veg="http://www.opengis.net/citygml/vegetation/3.0" xmlns:frn="http://www.opengis.net/citygml/cityfurniture/3.0" xmlns:dem="http://www.opengis.net/citygml/relief/3.0" xmlns:gen="http://www.opengis.net/citygml/generics/3.0" xmlns:app="http://www.opengis.net/citygml/appearance/3.0" xmlns:con="http://www.opengis.net/citygml/construction/3.0" xmlns:grp="http://www.opengis.net/citygml/cityobjectgroup/3.0" xmlns:dyn="http://www.opengis.net/citygml/dynamizer/3.0" xmlns:vers="http://www.opengis.net/citygml/versioning/3.0" xmlns:pcl="http://www.opengis.net/citygml/pointcloud/3.0" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://www.opengis.net/gml/3.2 http://schemas.opengis.net/gml/3.2.1/gml.xsd http://www.opengis.net/citygml/3.0 http://schemas.opengis.net/citygml/3.0/core.xsd http://www.opengis.net/citygml/building/3.0 http://schemas.opengis.net/citygml/building/3.0/building.xsd http://www.opengis.net/citygml/transportation/3.0 http://schemas.opengis.net/citygml/transportation/3.0/transportation.xsd http://www.opengis.net/citygml/bridge/3.0 http://schemas.opengis.net/citygml/bridge/3.0/bridge.xsd http://www.opengis.net/citygml/tunnel/3.0 http://schemas.opengis.net/citygml/tunnel/3.0/tunnel.xsd http://www.opengis.net/citygml/waterbody/3.0 http://schemas.opengis.net/citygml/waterbody/3.0/waterBody.xsd http://www.opengis.net/citygml/landuse/3.0 http://schemas.opengis.net/citygml/landuse/3.0/landUse.xsd http://www.opengis.net/citygml/vegetation/3.0 http://schemas.opengis.net/citygml/vegetation/3.0/vegetation.xsd http://www.opengis.net/citygml/cityfurniture/3.0 http://schemas.opengis.net/citygml/cityfurniture/3.0/cityFurniture.xsd http://www.opengis.net/citygml/relief/3.0 http://schemas.opengis.net/citygml/relief/3.0/relief.xsd http://www.opengis.net/citygml/generics/3.0 http://schemas.opengis.net/citygml/generics/3.0/generics.xsd http://www.opengis.net/citygml/appearance/3.0 http://schemas.opengis.net/citygml/appearance/3.0/appearance.xsd http://www.opengis.net/citygml/construction/3.0 http://schemas.opengis.net/citygml/construction/3.0/construction.xsd http://www.opengis.net/citygml/cityobjectgroup/3.0 http://schemas.opengis.net/citygml/cityobjectgroup/3.0/cityObjectGroup.xsd">
  <gml:boundedBy>
    <gml:Envelope srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
      <gml:lowerCorner>35.6998 139.8 0</gml:lowerCorner>
      <gml:upperCorner>35.701 139.801 10</gml:upperCorner>
    </gml:Envelope>
  </gml:boundedBy>
  <core:cityObjectMember>
    <bldg:Building gml:id="B1">
      <gml:name>textured building</gml:name>
      <core:boundary>
        <con:WallSurface gml:id="WS1">
          <core:lod2MultiSurface>
            <gml:MultiSurface srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
              <gml:surfaceMember>
                <gml:Polygon gml:id="poly_1">
                  <gml:exterior>
                    <gml:LinearRing gml:id="poly_1_e">
                      <gml:posList>35.7 139.8 0 35.7 139.801 0 35.7 139.801 10 35.7 139.8 10 35.7 139.8 0</gml:posList>
                    </gml:LinearRing>
                  </gml:exterior>
                  <gml:interior>
                    <gml:LinearRing gml:id="poly_1_i0">
                      <gml:posList>35.7 139.8004 3 35.7 139.8004 6 35.7 139.8006 6 35.7 139.8006 3 35.7 139.8004 3</gml:posList>
                    </gml:LinearRing>
                  </gml:interior>
                </gml:Polygon>
              </gml:surfaceMember>
            </gml:MultiSurface>
          </core:lod2MultiSurface>
        </con:WallSurface>
      </core:boundary>
      <core:boundary>
        <con:RoofSurface gml:id="RS1">
          <core:lod2MultiSurface>
            <gml:MultiSurface srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
              <gml:surfaceMember>
                <gml:Polygon gml:id="poly_2">
                  <gml:exterior>
                    <gml:LinearRing>
                      <gml:posList>35.7 139.8 10 35.7 139.801 10 35.701 139.801 10 35.701 139.8 10 35.7 139.8 10</gml:posList>
                    </gml:LinearRing>
                  </gml:exterior>
                </gml:Polygon>
              </gml:surfaceMember>
            </gml:MultiSurface>
          </core:lod2MultiSurface>
        </con:RoofSurface>
      </core:boundary>
    </bldg:Building>
  </core:cityObjectMember>
  <core:cityObjectMember>
    <frn:CityFurniture gml:id="F1">
      <gml:name>textured bench</gml:name>
      <core:lod2MultiSurface>
        <gml:MultiSurface srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
          <gml:surfaceMember>
            <gml:Polygon gml:id="poly_3">
              <gml:exterior>
                <gml:LinearRing gml:id="poly_3_e">
                  <gml:posList>35.6998 139.8002 0 35.6998 139.8004 0 35.6998 139.8004 1 35.6998 139.8002 1 35.6998 139.8002 0</gml:posList>
                </gml:LinearRing>
              </gml:exterior>
            </gml:Polygon>
          </gml:surfaceMember>
        </gml:MultiSurface>
      </core:lod2MultiSurface>
    </frn:CityFurniture>
  </core:cityObjectMember>
  <core:appearanceMember>
    <app:Appearance>
      <app:theme>rgbTexture</app:theme>
      <app:surfaceData>
        <app:X3DMaterial>
          <app:ambientIntensity>0</app:ambientIntensity>
          <app:diffuseColor>1 1 1</app:diffuseColor>
          <app:specularColor>0 0 0</app:specularColor>
          <app:target>#poly_1</app:target>
        </app:X3DMaterial>
      </app:surfaceData>
      <app:surfaceData>
        <app:X3DMaterial>
          <app:ambientIntensity>0.5</app:ambientIntensity>
          <app:diffuseColor>0.75 0.25 0.125</app:diffuseColor>
          <app:specularColor>0.125 0.125 0.125</app:specularColor>
          <app:target>#poly_2</app:target>
        </app:X3DMaterial>
      </app:surfaceData>
      <app:surfaceData>
        <app:ParameterizedTexture>
          <app:imageURI>expected_output_appearance/wall.png</app:imageURI>
          <app:mimeType>image/png</app:mimeType>
          <app:textureParameterization>
            <app:TextureAssociation>
              <app:target>#poly_1</app:target>
              <app:textureParameterization>
                <app:TexCoordList>
                  <app:textureCoordinates>0 0 1 0 1 1 0 1 0 0</app:textureCoordinates>
                  <app:textureCoordinates>0.375 0.25 0.375 0.75 0.625 0.75 0.625 0.25 0.375 0.25</app:textureCoordinates>
                  <app:ring>#poly_1_e</app:ring>
                  <app:ring>#poly_1_i0</app:ring>
                </app:TexCoordList>
              </app:textureParameterization>
            </app:TextureAssociation>
          </app:textureParameterization>
        </app:ParameterizedTexture>
      </app:surfaceData>
    </app:Appearance>
  </core:appearanceMember>
  <core:appearanceMember>
    <app:Appearance>
      <app:theme>rgbTexture</app:theme>
      <app:surfaceData>
        <app:X3DMaterial>
          <app:ambientIntensity>0</app:ambientIntensity>
          <app:diffuseColor>1 1 1</app:diffuseColor>
          <app:specularColor>0 0 0</app:specularColor>
          <app:target>#poly_3</app:target>
        </app:X3DMaterial>
      </app:surfaceData>
      <app:surfaceData>
        <app:ParameterizedTexture>
          <app:imageURI>expected_output_appearance/wall.png</app:imageURI>
          <app:mimeType>image/png</app:mimeType>
          <app:textureParameterization>
            <app:TextureAssociation>
              <app:target>#poly_3</app:target>
              <app:textureParameterization>
                <app:TexCoordList>
                  <app:textureCoordinates>0 0 0.5 0 0.5 0.25 0 0.25 0 0</app:textureCoordinates>
                  <app:ring>#poly_3_e</app:ring>
                </app:TexCoordList>
              </app:textureParameterization>
            </app:TextureAssociation>
          </app:textureParameterization>
        </app:ParameterizedTexture>
      </app:surfaceData>
    </app:Appearance>
  </core:appearanceMember>
</core:CityModel>