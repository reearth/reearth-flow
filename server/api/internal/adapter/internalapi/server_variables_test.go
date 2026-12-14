package internalapi

import (
	"context"
	"testing"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/adapter"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/parameter"
	"github.com/reearth/reearth-flow/api/pkg/project"
	flowv1 "github.com/reearth/reearth-proto/gen/go/flow/v1"
	"github.com/reearth/reearthx/rerror"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
	"google.golang.org/grpc/codes"
	"google.golang.org/grpc/status"
)

// fakeParameters answers FetchViewableByProject and records what it was asked.
// Any other method panics through the nil embedded interface.
type fakeParameters struct {
	interfaces.Parameter
	list   *parameter.ParameterList
	err    error
	called []id.ProjectID
}

func (f *fakeParameters) FetchViewableByProject(_ context.Context, p *project.Project) (*parameter.ParameterList, error) {
	f.called = append(f.called, p.ID())
	return f.list, f.err
}

func withVariables(p *project.Project, f *fakeParameters) context.Context {
	return adapter.AttachUsecases(context.Background(), &interfaces.Container{
		Project:   &fakeProjects{project: p},
		Parameter: f,
	})
}

func TestListProjectVariables(t *testing.T) {
	p := project.New().NewID().Workspace(accountsid.NewWorkspaceID()).Alias("roads").MustBuild()
	v, err := parameter.New().ProjectID(p.ID()).Name("city").Type(parameter.TypeText).
		Public(true).DefaultValue("Tokyo").Build()
	require.NoError(t, err)
	byID := &flowv1.ProjectRef{Ref: &flowv1.ProjectRef_Id{Id: p.ID().String()}}

	t.Run("by id", func(t *testing.T) {
		f := &fakeParameters{list: parameter.NewParameterList([]*parameter.Parameter{v})}
		res, err := NewServer().ListProjectVariables(withVariables(p, f), &flowv1.ListProjectVariablesRequest{Project: byID})
		require.NoError(t, err)
		require.Len(t, res.GetVariables(), 1)
		assert.Equal(t, "city", res.GetVariables()[0].GetName())
		assert.Equal(t, "Tokyo", res.GetVariables()[0].GetDefaultValue().GetStringValue())
		assert.Equal(t, []id.ProjectID{p.ID()}, f.called)
	})

	t.Run("by alias", func(t *testing.T) {
		f := &fakeParameters{list: parameter.NewParameterList([]*parameter.Parameter{v})}
		res, err := NewServer().ListProjectVariables(withVariables(p, f), &flowv1.ListProjectVariablesRequest{
			Project: &flowv1.ProjectRef{Ref: &flowv1.ProjectRef_Alias{Alias: &flowv1.ProjectAlias{
				WorkspaceId: p.Workspace().String(), Alias: "roads",
			}}},
		})
		require.NoError(t, err)
		assert.Len(t, res.GetVariables(), 1)
		assert.Equal(t, []id.ProjectID{p.ID()}, f.called)
	})

	t.Run("no variables", func(t *testing.T) {
		f := &fakeParameters{list: parameter.NewParameterList([]*parameter.Parameter{})}
		res, err := NewServer().ListProjectVariables(withVariables(p, f), &flowv1.ListProjectVariablesRequest{Project: byID})
		require.NoError(t, err)
		assert.Empty(t, res.GetVariables())
	})

	t.Run("a hidden project is NOT_FOUND before variables are read", func(t *testing.T) {
		f := &fakeParameters{}
		_, err := NewServer().ListProjectVariables(withVariables(p, f), &flowv1.ListProjectVariablesRequest{
			Project: &flowv1.ProjectRef{Ref: &flowv1.ProjectRef_Id{Id: id.NewProjectID().String()}},
		})
		assert.Equal(t, codes.NotFound, status.Code(err))
		assert.Empty(t, f.called)
	})

	t.Run("the usecase's NOT_FOUND is passed on", func(t *testing.T) {
		f := &fakeParameters{err: rerror.ErrNotFound}
		_, err := NewServer().ListProjectVariables(withVariables(p, f), &flowv1.ListProjectVariablesRequest{Project: byID})
		assert.Equal(t, codes.NotFound, status.Code(err))
	})

	t.Run("invalid project", func(t *testing.T) {
		for name, ref := range map[string]*flowv1.ProjectRef{
			"none":   nil,
			"bad id": {Ref: &flowv1.ProjectRef_Id{Id: "not-an-id"}},
		} {
			f := &fakeParameters{}
			_, err := NewServer().ListProjectVariables(withVariables(p, f), &flowv1.ListProjectVariablesRequest{Project: ref})
			assert.Equal(t, codes.InvalidArgument, status.Code(err), name)
			assert.Empty(t, f.called, name)
		}
	})
}

func TestToProjectVariables(t *testing.T) {
	pid := id.NewProjectID()
	build := func(b *parameter.Builder) *parameter.Parameter {
		p, err := b.ProjectID(pid).Build()
		require.NoError(t, err)
		return p
	}
	choice := build(parameter.New().Name("mode").Type(parameter.TypeChoice).Required(true).Public(true).
		DefaultValue("fast").Config(map[string]any{"choices": []any{"fast", "slow"}}).Index(2))
	// What the usecase hands over for a private variable on a public project.
	withheld := build(parameter.New().Name("token").Type(parameter.TypeText).Public(false).
		DefaultValue("secret").Index(0)).WithoutValue()
	list := build(parameter.New().Name("layers").Type(parameter.TypeArray).Public(true).
		DefaultValue([]string{"a", "b"}).Config(map[string]any{"choices": []any{"ignored"}}).Index(1))
	geometry := build(parameter.New().Name("area").Type(parameter.TypeGeometry).Public(true).Index(3))

	got := toProjectVariables(context.Background(), parameter.NewParameterList([]*parameter.Parameter{withheld, nil, list, choice, geometry}))
	require.Len(t, got, 4, "nil entries are skipped")

	names := make([]string, len(got))
	for i, v := range got {
		names[i] = v.GetName()
	}
	assert.Equal(t, []string{"token", "layers", "mode", "area"}, names, "in the order given")

	tok := got[0]
	assert.Equal(t, withheld.ID().String(), tok.GetId())
	assert.False(t, tok.GetPublic())
	assert.Equal(t, flowv1.VariableType_VARIABLE_TYPE_TEXT, tok.GetType())
	assert.Nil(t, tok.GetDefaultValue(), "a withheld value stays unset")
	assert.NotContains(t, tok.String(), "secret")

	layers := got[1]
	assert.Equal(t, flowv1.VariableType_VARIABLE_TYPE_ARRAY, layers.GetType())
	assert.Equal(t, []any{"a", "b"}, layers.GetDefaultValue().AsInterface(), "typed slices are converted")
	assert.Empty(t, layers.GetChoices(), "choices are for CHOICE variables only")

	mode := got[2]
	assert.Equal(t, flowv1.VariableType_VARIABLE_TYPE_CHOICE, mode.GetType())
	assert.True(t, mode.GetRequired())
	assert.True(t, mode.GetPublic())
	assert.Equal(t, "fast", mode.GetDefaultValue().GetStringValue())
	assert.Equal(t, []string{"fast", "slow"}, mode.GetChoices())

	area := got[3]
	assert.Equal(t, flowv1.VariableType_VARIABLE_TYPE_UNSPECIFIED, area.GetType(), "a type callers cannot set")
	assert.Nil(t, area.GetDefaultValue())

	unconvertible := build(parameter.New().Name("bad").Type(parameter.TypeText).Public(true).
		DefaultValue(struct{}{}))
	bad := toProjectVariables(context.Background(), parameter.NewParameterList([]*parameter.Parameter{unconvertible}))
	require.Len(t, bad, 1)
	assert.Nil(t, bad[0].GetDefaultValue(), "a value structpb cannot hold stays unset")

	empty := toProjectVariables(context.Background(), nil)
	assert.NotNil(t, empty)
	assert.Empty(t, empty)
}
