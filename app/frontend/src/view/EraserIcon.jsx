// The icon of the eraser: a block lying aslant on the line it rubs, drawn in the weight of the outlined
// icons beside it (Material's icons hold none).
import SvgIcon from '@mui/material/SvgIcon';

export function EraserIcon(props) {
  return (
    <SvgIcon {...props}>
      <g fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
        <path d="M8.6 19.5 3.9 14.8a1.6 1.6 0 0 1 0-2.3l8.4-8.4a1.6 1.6 0 0 1 2.3 0l5.5 5.5a1.6 1.6 0 0 1 0 2.3l-7.6 7.6z" />
        <path d="M8.1 8.3l7.6 7.6" />
        <path d="M8.6 19.5h12" />
      </g>
    </SvgIcon>
  );
}
