package app

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/labstack/echo/v4"
	"github.com/stretchr/testify/assert"
)

const testActionsJSON = `{"actions":[{"name":"GeoJSON Reader","type":"source","description":"Reads features from a GeoJSON file","inputPorts":[],"outputPorts":["output"],"categories":["Input"],"tags":[],"parameter":{},"builtin":false}]}`

// fakeActionsReader serves testActionsJSON, or err if set.
type fakeActionsReader struct{ err error }

func (r fakeActionsReader) ReadActions(context.Context, string) (io.ReadCloser, error) {
	if r.err != nil {
		return nil, r.err
	}
	return io.NopCloser(strings.NewReader(testActionsJSON)), nil
}

func resetTestData() {
	actionsDataMap = make(map[string]ActionsData)
	actionsRepo = fakeActionsReader{}
	actionsFallbackBaseURL = "https://raw.githubusercontent.com/reearth/reearth-flow/main/engine/schema/"
}

func TestLoadActionsData_FromBucket(t *testing.T) {
	resetTestData()
	data, err := loadActionsData("")
	assert.NoError(t, err)
	assert.Equal(t, "GeoJSON Reader", data.Actions[0].Name)
}

func TestLoadActionsData_FallbackToHTTP(t *testing.T) {
	resetTestData()
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		_, _ = w.Write([]byte(testActionsJSON))
	}))
	defer srv.Close()
	actionsRepo = fakeActionsReader{err: errors.New("bucket down")}
	actionsFallbackBaseURL = srv.URL + "/"

	data, err := loadActionsData("en")
	assert.NoError(t, err)
	assert.NotEmpty(t, data.Actions)
}

func TestLoadActionsData(t *testing.T) {
	tests := []struct {
		name     string
		lang     string
		cacheKey string
	}{
		{"Default language", "", ""},
		{"English resolves to base", "en", ""},
		{"Unknown language falls back to base", "invalid", ""},
		{"Region variant falls back to base", "en-US", ""},
		{"Japanese", "ja", "ja"},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			resetTestData()
			data, err := loadActionsData(tt.lang)
			assert.NoError(t, err)
			assert.NotEmpty(t, data.Actions)

			// Verify cache under the normalized key.
			cached, ok := actionsDataMap[tt.cacheKey]
			assert.True(t, ok)
			assert.Equal(t, data, cached)
		})
	}
}

// TestLoadActionsData_EnAndUnknownUseBase asserts that "en" and any unknown
// language resolve to the exact same content as the base schema and share a
// single cache entry rather than caching duplicate copies.
func TestLoadActionsData_EnAndUnknownUseBase(t *testing.T) {
	resetTestData()
	base, err := loadActionsData("")
	assert.NoError(t, err)

	for _, lang := range []string{"en", "en-US", "xx"} {
		got, err := loadActionsData(lang)
		assert.NoError(t, err)
		assert.Equal(t, base, got, "lang %q should resolve to the base schema", lang)
		_, cached := actionsDataMap[lang]
		assert.False(t, cached, "lang %q must not get its own cache entry", lang)
	}
}

func TestListActions(t *testing.T) {
	e := echo.New()
	tests := []struct {
		name     string
		query    string
		lang     string
		wantCode int
	}{
		{"Default language", "", "", http.StatusOK},
		{"English", "", "en", http.StatusOK},
		{"Japanese language", "", "ja", http.StatusOK},
		{"Unknown language falls back to base", "", "invalid", http.StatusOK},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			resetTestData()
			req := httptest.NewRequest(http.MethodGet, "/actions?lang="+tt.lang+tt.query, nil)
			rec := httptest.NewRecorder()
			c := e.NewContext(req, rec)

			err := listActions(c)
			assert.NoError(t, err)
			assert.Equal(t, tt.wantCode, rec.Code)

			if tt.wantCode == http.StatusOK {
				var response []ActionSummary
				err := json.Unmarshal(rec.Body.Bytes(), &response)
				assert.NoError(t, err)
				assert.NotEmpty(t, response)
			}
		})
	}
}

func TestListActionsHiddenFilter(t *testing.T) {
	// "GeoJSON Reader" is in baseActions; "PLATEAU4.SolarPositionCalculator" is not.
	testActions := []Action{
		{Name: "GeoJSON Reader", Type: ActionTypeSource, Description: "visible", Categories: []string{"Input"}},
		{Name: "PLATEAU4.SolarPositionCalculator", Type: ActionTypeProcessor, Description: "not in allow-list", Categories: []string{"PLATEAU"}},
	}

	resetTestData()
	actionsDataMap[""] = ActionsData{Actions: testActions}

	e := echo.New()
	req := httptest.NewRequest(http.MethodGet, "/actions", nil)
	rec := httptest.NewRecorder()
	c := e.NewContext(req, rec)

	err := listActions(c)
	assert.NoError(t, err)
	assert.Equal(t, http.StatusOK, rec.Code)

	var response []ActionSummary
	err = json.Unmarshal(rec.Body.Bytes(), &response)
	assert.NoError(t, err)
	assert.Len(t, response, 1)
	assert.Equal(t, "GeoJSON Reader", response[0].Name)
}

func TestPaletteHiddenActionIsUnlistedButServed(t *testing.T) {
	const hidden = "PLATEAU4.DestinationMeshCodeExtractor"
	assert.True(t, paletteHidden[hidden])
	assert.True(t, baseActions[hidden])

	resetTestData()
	actionsDataMap[""] = ActionsData{Actions: []Action{
		{Name: "GeoJSON Reader", Type: ActionTypeSource, Categories: []string{"Input"}},
		{Name: hidden, Type: ActionTypeProcessor, Categories: []string{"PLATEAU"}},
	}}
	e := echo.New()

	rec := httptest.NewRecorder()
	assert.NoError(t, listActions(e.NewContext(httptest.NewRequest(http.MethodGet, "/actions", nil), rec)))
	var listed []ActionSummary
	assert.NoError(t, json.Unmarshal(rec.Body.Bytes(), &listed))
	assert.Len(t, listed, 1)
	assert.Equal(t, "GeoJSON Reader", listed[0].Name)

	rec = httptest.NewRecorder()
	assert.NoError(t, getSegregatedActions(e.NewContext(httptest.NewRequest(http.MethodGet, "/actions/segregated", nil), rec)))
	var segregated SegregatedActions
	assert.NoError(t, json.Unmarshal(rec.Body.Bytes(), &segregated))
	assert.Empty(t, segregated.ByCategory["PLATEAU"])
	assert.Empty(t, segregated.ByType[string(ActionTypeProcessor)])

	// A workflow that already holds the action still loads its schema.
	rec = httptest.NewRecorder()
	c := e.NewContext(httptest.NewRequest(http.MethodGet, "/actions/"+hidden, nil), rec)
	c.SetParamNames("id")
	c.SetParamValues(hidden)
	assert.NoError(t, getActionDetails(c))
	assert.Equal(t, http.StatusOK, rec.Code)
}

func TestGetSegregatedActions(t *testing.T) {
	testActions := []Action{
		{
			Name:        "CSV Writer",
			Type:        ActionTypeSink,
			Description: "Writes features to a CSV file",
			Categories:  []string{"File"},
		},
		{
			Name:        "Router",
			Type:        ActionTypeProcessor,
			Description: "Action for port forwarding",
			Categories:  []string{},
		},
		{
			Name:        "PLATEAU4.SolarPositionCalculator",
			Type:        ActionTypeProcessor,
			Description: "Not in allow-list",
			Categories:  []string{"PLATEAU"},
		},
	}

	tests := []struct {
		name     string
		lang     string
		cacheKey string
		wantCode int
	}{
		{"Default language", "", "", http.StatusOK},
		{"English resolves to base", "en", "", http.StatusOK},
		{"Japanese", "ja", "ja", http.StatusOK},
		{"Unknown language falls back to base", "invalid", "", http.StatusOK},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			resetTestData()
			actionsDataMap[tt.cacheKey] = ActionsData{Actions: testActions}

			e := echo.New()
			req := httptest.NewRequest(http.MethodGet, "/actions/segregated?lang="+tt.lang, nil)
			rec := httptest.NewRecorder()
			c := e.NewContext(req, rec)

			err := getSegregatedActions(c)
			assert.NoError(t, err)
			assert.Equal(t, tt.wantCode, rec.Code)

			if tt.wantCode == http.StatusOK {
				var response SegregatedActions
				err = json.Unmarshal(rec.Body.Bytes(), &response)
				assert.NoError(t, err)
				assert.NotEmpty(t, response.ByCategory)
				assert.NotEmpty(t, response.ByType)
				assert.NotContains(t, response.ByCategory, "PLATEAU", "action not in allow-list must not appear")
			}
		})
	}
}

func TestGetActionDetails(t *testing.T) {
	testAction := Action{
		Name:        "GeoJSON Reader",
		Type:        ActionTypeSource,
		Description: "Test action description",
		Categories:  []string{"File"},
	}
	hiddenAction := Action{
		Name:        "PLATEAU4.SolarPositionCalculator",
		Type:        ActionTypeProcessor,
		Description: "Not in allow-list",
		Categories:  []string{"PLATEAU"},
	}

	tests := []struct {
		name     string
		lang     string
		cacheKey string
		id       string
		wantCode int
	}{
		{"Default language", "", "", testAction.Name, http.StatusOK},
		{"English resolves to base", "en", "", testAction.Name, http.StatusOK},
		{"Japanese", "ja", "ja", testAction.Name, http.StatusOK},
		{"Unknown language falls back to base", "invalid", "", testAction.Name, http.StatusOK},
		{"Not found", "en", "", "NonExistent", http.StatusNotFound},
		{"Hidden action returns 404", "", "", hiddenAction.Name, http.StatusNotFound},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			resetTestData()
			actionsDataMap[tt.cacheKey] = ActionsData{Actions: []Action{testAction, hiddenAction}}

			e := echo.New()
			req := httptest.NewRequest(http.MethodGet, "/?lang="+tt.lang, nil)
			rec := httptest.NewRecorder()
			c := e.NewContext(req, rec)
			c.SetPath("/actions/:id")
			c.SetParamNames("id")
			c.SetParamValues(tt.id)

			err := getActionDetails(c)
			assert.NoError(t, err)
			assert.Equal(t, tt.wantCode, rec.Code)

			if tt.wantCode == http.StatusOK {
				var response Action
				err = json.Unmarshal(rec.Body.Bytes(), &response)
				assert.NoError(t, err)
				assert.Equal(t, testAction.Name, response.Name)
			}
		})
	}
}

// jsonKeyOrder returns the keys of a JSON object in the order they appear in raw.
func jsonKeyOrder(t *testing.T, raw json.RawMessage) []string {
	t.Helper()

	dec := json.NewDecoder(bytes.NewReader(raw))
	tok, err := dec.Token()
	assert.NoError(t, err)
	assert.Equal(t, json.Delim('{'), tok)

	var keys []string
	for dec.More() {
		key, err := dec.Token()
		if !assert.NoError(t, err) {
			break
		}
		keys = append(keys, key.(string))

		var skip json.RawMessage
		if !assert.NoError(t, dec.Decode(&skip)) {
			break
		}
	}
	return keys
}

// Property order in a JSON Schema is meaningful — it drives the field order the
// UI renders. Decoding Action.Parameter into a map would let encoding/json sort
// the keys alphabetically on the way out, so it is kept as raw bytes.
func TestGetActionDetailsPreservesParameterOrder(t *testing.T) {
	// Deliberately not in alphabetical order, at both the top level and nested.
	const parameter = `{` +
		`"type":"object",` +
		`"properties":{` +
		`"method":{"type":"string"},` +
		`"aggregateAttributes":{"type":"object","properties":{"newAttribute":{"type":"string"},"attribute":{"type":"string"}}},` +
		`"calculationValue":{"type":"integer"},` +
		`"calculation":{"type":"string"}` +
		`}}`

	resetTestData()
	actionsDataMap[""] = ActionsData{Actions: []Action{{
		Name:      "GeoJSON Reader",
		Type:      ActionTypeSource,
		Parameter: json.RawMessage(parameter),
	}}}

	e := echo.New()
	req := httptest.NewRequest(http.MethodGet, "/", nil)
	rec := httptest.NewRecorder()
	c := e.NewContext(req, rec)
	c.SetPath("/actions/:id")
	c.SetParamNames("id")
	c.SetParamValues("GeoJSON Reader")

	assert.NoError(t, getActionDetails(c))
	assert.Equal(t, http.StatusOK, rec.Code)

	var response Action
	assert.NoError(t, json.Unmarshal(rec.Body.Bytes(), &response))

	var served map[string]json.RawMessage
	assert.NoError(t, json.Unmarshal(response.Parameter, &served))

	assert.Equal(t,
		[]string{"method", "aggregateAttributes", "calculationValue", "calculation"},
		jsonKeyOrder(t, served["properties"]),
		"top-level property order must survive the round trip")

	var props map[string]json.RawMessage
	assert.NoError(t, json.Unmarshal(served["properties"], &props))

	var nested map[string]json.RawMessage
	assert.NoError(t, json.Unmarshal(props["aggregateAttributes"], &nested))

	assert.Equal(t,
		[]string{"newAttribute", "attribute"},
		jsonKeyOrder(t, nested["properties"]),
		"nested property order must survive the round trip")
}

func TestGetActionDetailsNotFound(t *testing.T) {
	e := echo.New()
	req := httptest.NewRequest(http.MethodGet, "/", nil)
	rec := httptest.NewRecorder()
	c := e.NewContext(req, rec)
	c.SetPath("/actions/:id")
	c.SetParamNames("id")
	c.SetParamValues("NonExistentAction")

	err := getActionDetails(c)
	assert.NoError(t, err)
	assert.Equal(t, http.StatusNotFound, rec.Code)

	var response map[string]string
	err = json.Unmarshal(rec.Body.Bytes(), &response)
	assert.NoError(t, err)
	assert.Equal(t, "Action not found", response["error"])
}

func TestMatchesSearch(t *testing.T) {
	action := Action{
		Name:        "TestAction",
		Type:        ActionTypeProcessor,
		Description: "This is a test action",
		Categories:  []string{"TestCategory", "AnotherCategory"},
		Tags:        []string{"citygml", "3d"},
	}

	tests := []struct {
		name       string
		query      string
		category   string
		actionType string
		want       bool
	}{
		{"Full match", "TestAction", "", "", true},
		{"Partial match name", "Test", "", "", true},
		{"Partial match description", "test action", "", "", true},
		{"Match category", "", "TestCategory", "", true},
		{"Match type", "", "", "processor", true},
		{"No match", "NonExistent", "", "", false},
		{"Wrong category", "", "WrongCategory", "", false},
		{"Wrong type", "", "", "source", false},
		{"Partial match with type and category", "Test", "TestCategory", "processor", true},
		{"Match by tag", "citygml", "", "", true},
		{"Match by partial tag", "city", "", "", true},
		{"No match wrong tag", "shapefile", "", "", false},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			got := matchesSearch(action, tt.query, tt.category, tt.actionType)
			assert.Equal(t, tt.want, got)
		})
	}
}

func TestPartialMatch(t *testing.T) {
	tests := []struct {
		name  string
		s     string
		query string
		want  bool
	}{
		{"Full match", "Test String", "Test String", true},
		{"Partial match", "Test String", "Test", true},
		{"Multiple word match", "Test String Example", "Test Example", true},
		{"Case insensitive", "Test String", "test string", true},
		{"No match", "Test String", "Nonexistent", false},
		{"Partial word no match", "TestString", "String Test", false},
		{"Partial word match", "TestString", "Test", true},
		{"Multiple partial word match", "TestString ExampleWord", "Test Exam", true},
		{"Order independent", "First Second Third", "Third First", true},
		{"Substring in middle no match", "ThisIsALongString", "IsA", false},
		{"Multiple words in one no match", "ThisIsALongString", "This Long", false},
		{"Split word no match", "TestString", "Test String", false},
		{"Exact word start required", "TestString", "Str", false},
		{"Partial match at word start", "Test String", "Te Str", true},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			got := partialMatch(tt.s, tt.query)
			assert.Equal(t, tt.want, got, "partialMatch(%v, %v)", tt.s, tt.query)
		})
	}
}

func TestContainsCaseInsensitive(t *testing.T) {
	slice := []string{"Test", "Sample", "Example"}

	tests := []struct {
		name string
		s    string
		want bool
	}{
		{"Exact match", "Test", true},
		{"Case insensitive match", "test", true},
		{"No match", "Nonexistent", false},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			got := containsCaseInsensitive(slice, tt.s)
			assert.Equal(t, tt.want, got)
		})
	}
}
