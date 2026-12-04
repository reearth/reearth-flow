package interactor

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/url"
	"path"

	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/pkg/parameter"
	"github.com/reearth/reearth-flow/api/pkg/variable"
	"gopkg.in/yaml.v3"
)

// openWorkflow opens the workflow file stored at workflowURL.
func openWorkflow(ctx context.Context, files gateway.File, workflowURL string) (io.ReadCloser, string, error) {
	u, err := url.Parse(workflowURL)
	if err != nil {
		return nil, "", fmt.Errorf("parse workflow url: %w", err)
	}
	name := path.Base(u.Path)
	if name == "." || name == "/" {
		return nil, "", gateway.ErrInvalidFile
	}

	r, _, err := files.ReadWorkflow(ctx, name)
	if err != nil {
		return nil, "", fmt.Errorf("read workflow %s: %w", name, err)
	}
	return r, name, nil
}

// readWorkflow reads a whole workflow file. The file is JSON when the editor
// uploads it and may be YAML when uploaded by hand.
func readWorkflow(ctx context.Context, files gateway.File, workflowURL string) (map[string]any, error) {
	r, name, err := openWorkflow(ctx, files, workflowURL)
	if err != nil {
		return nil, err
	}
	defer func() { _ = r.Close() }()

	b, err := io.ReadAll(r)
	if err != nil {
		return nil, fmt.Errorf("read workflow %s: %w", name, err)
	}
	var fromJSON map[string]any
	if json.Unmarshal(b, &fromJSON) == nil {
		return fromJSON, nil
	}
	var fromYAML map[string]any
	if err := yaml.Unmarshal(b, &fromYAML); err != nil {
		return nil, fmt.Errorf("decode workflow %s: %w", name, err)
	}
	return fromYAML, nil
}

// readWorkflowWith reads the `with` block of the workflow file a deployment
// uploaded. A run that sets no values of its own hands the worker none, and
// the worker takes these instead, so they are what such a run ran with. The
// file is JSON when the editor deploys it and may be YAML when uploaded by
// hand; YAML reads both.
func readWorkflowWith(ctx context.Context, files gateway.File, workflowURL string) (map[string]any, error) {
	r, name, err := openWorkflow(ctx, files, workflowURL)
	if err != nil {
		return nil, err
	}
	defer func() { _ = r.Close() }()

	var wf struct {
		With map[string]any `yaml:"with"`
	}
	if err := yaml.NewDecoder(r).Decode(&wf); err != nil && !errors.Is(err, io.EOF) {
		return nil, fmt.Errorf("decode workflow %s: %w", name, err)
	}
	return wf.With, nil
}

// workflowWithVariables types a workflow file's `with` values by the
// deployment's variables, for the job's record. A value is kept as the file
// holds it when its variable's type cannot read it, since that is still what
// the worker ran with. A key the deployment does not define is recorded as
// text.
func workflowWithVariables(defs []*parameter.Parameter, with map[string]any) map[string]variable.Variable {
	if len(with) == 0 {
		return nil
	}
	types := make(map[string]parameter.Type, len(defs))
	for _, p := range defs {
		if p != nil {
			types[p.Name()] = p.Type()
		}
	}

	out := make(map[string]variable.Variable, len(with))
	for k, v := range with {
		t, defined := types[k]
		if !defined {
			t = parameter.TypeText
		}
		if v != nil {
			if c, ok := coerceValue(v, t); ok {
				v = c
			}
		}
		out[k] = variable.Variable{Key: k, Type: t, Value: v}
	}
	return out
}
