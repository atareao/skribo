import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useBlocker } from 'react-router-dom';
import type { Blocker } from 'react-router-dom';
import type { PostStatus, PostType, Visibility } from '../types/content';
import {
  useDraftAutosave,
  useUnsavedChangesWarning,
} from './useDraftAutosave';
import { EMPTY_DRAFT } from '../components/post-editor/postEditorDraft';
import type { PostDraftData } from '../components/post-editor/postEditorDraft';

export interface UsePostEditorStateOptions {
  draftKey: string;
  /** Condiciones externas de autosave (cargando/cargando-error/guardando/ya-guardado). isDirty se suma internamente. */
  autosaveEnabled: boolean;
  savedRef: React.MutableRefObject<boolean>;
}

export interface UsePostEditorStateResult {
  slug: string;
  postType: PostType;
  title: string;
  summary: string;
  contentMd: string;
  postStatus: PostStatus;
  visibility: Visibility;
  tutorialId: string;
  chapterOrder: number;
  featuredMediaId: string | null;
  featuredImageUrl: string | null;
  metaTitle: string;
  metaDescription: string;
  canonicalUrl: string;
  ogTitle: string;
  ogDescription: string;
  ogImageId: string | null;
  ogImageUrl: string | null;
  robotsNoindex: boolean;
  focusKeyword: string;
  templateName: string | null;
  termInput: string;
  podcastAudioUrl: string;
  podcastAudioType: string;
  podcastDurationSeconds: number | undefined;
  podcastEpisodeNumber: number | undefined;
  podcastSeasonNumber: number | undefined;
  podcastEpisodeType: string;
  podcastExplicit: boolean;
  podcastGuid: string;
  softwareVersion: string;
  softwareLicense: string;
  softwareRepositoryUrl: string;
  softwareDownloadUrl: string;
  softwareChangelogMd: string;
  softwareRequirementsMd: string;
  softwarePlatform: string;
  softwareArchitecture: string;
  setSlug: React.Dispatch<React.SetStateAction<string>>;
  setPostType: React.Dispatch<React.SetStateAction<PostType>>;
  setTitle: React.Dispatch<React.SetStateAction<string>>;
  setSummary: React.Dispatch<React.SetStateAction<string>>;
  setContentMd: React.Dispatch<React.SetStateAction<string>>;
  setPostStatus: React.Dispatch<React.SetStateAction<PostStatus>>;
  setVisibility: React.Dispatch<React.SetStateAction<Visibility>>;
  setTutorialId: React.Dispatch<React.SetStateAction<string>>;
  setChapterOrder: React.Dispatch<React.SetStateAction<number>>;
  setFeaturedMediaId: React.Dispatch<React.SetStateAction<string | null>>;
  setFeaturedImageUrl: React.Dispatch<React.SetStateAction<string | null>>;
  setMetaTitle: React.Dispatch<React.SetStateAction<string>>;
  setMetaDescription: React.Dispatch<React.SetStateAction<string>>;
  setCanonicalUrl: React.Dispatch<React.SetStateAction<string>>;
  setOgTitle: React.Dispatch<React.SetStateAction<string>>;
  setOgDescription: React.Dispatch<React.SetStateAction<string>>;
  setOgImageId: React.Dispatch<React.SetStateAction<string | null>>;
  setOgImageUrl: React.Dispatch<React.SetStateAction<string | null>>;
  setRobotsNoindex: React.Dispatch<React.SetStateAction<boolean>>;
  setFocusKeyword: React.Dispatch<React.SetStateAction<string>>;
  setTemplateName: React.Dispatch<React.SetStateAction<string | null>>;
  setTermInput: React.Dispatch<React.SetStateAction<string>>;
  setPodcastAudioUrl: React.Dispatch<React.SetStateAction<string>>;
  setPodcastAudioType: React.Dispatch<React.SetStateAction<string>>;
  setPodcastDurationSeconds: React.Dispatch<React.SetStateAction<number | undefined>>;
  setPodcastEpisodeNumber: React.Dispatch<React.SetStateAction<number | undefined>>;
  setPodcastSeasonNumber: React.Dispatch<React.SetStateAction<number | undefined>>;
  setPodcastEpisodeType: React.Dispatch<React.SetStateAction<string>>;
  setPodcastExplicit: React.Dispatch<React.SetStateAction<boolean>>;
  setPodcastGuid: React.Dispatch<React.SetStateAction<string>>;
  setSoftwareVersion: React.Dispatch<React.SetStateAction<string>>;
  setSoftwareLicense: React.Dispatch<React.SetStateAction<string>>;
  setSoftwareRepositoryUrl: React.Dispatch<React.SetStateAction<string>>;
  setSoftwareDownloadUrl: React.Dispatch<React.SetStateAction<string>>;
  setSoftwareChangelogMd: React.Dispatch<React.SetStateAction<string>>;
  setSoftwareRequirementsMd: React.Dispatch<React.SetStateAction<string>>;
  setSoftwarePlatform: React.Dispatch<React.SetStateAction<string>>;
  setSoftwareArchitecture: React.Dispatch<React.SetStateAction<string>>;
  applyDraftData: (data: PostDraftData) => void;
  currentDraftData: PostDraftData;
  isDirty: boolean;
  baseline: PostDraftData;
  setBaseline: React.Dispatch<React.SetStateAction<PostDraftData>>;
  blocker: Blocker;
}

/**
 * Estado completo del editor de posts: campos, snapshot dirty (baseline),
 * autosave de borrador y guardia de navegación. Semántica idéntica a la
 * que vivía inline en PostEditor.
 */
export default function usePostEditorState({
  draftKey,
  autosaveEnabled,
  savedRef,
}: UsePostEditorStateOptions): UsePostEditorStateResult {
  const [slug, setSlug] = useState('');
  const [postType, setPostType] = useState<PostType>('post');
  const [title, setTitle] = useState('');
  const [summary, setSummary] = useState('');
  const [contentMd, setContentMd] = useState('');
  const [postStatus, setPostStatus] = useState<PostStatus>('draft');
  const [visibility, setVisibility] = useState<Visibility>('public');
  const [tutorialId, setTutorialId] = useState('');
  const [chapterOrder, setChapterOrder] = useState<number>(0);
  const [featuredMediaId, setFeaturedMediaId] = useState<string | null>(null);
  const [featuredImageUrl, setFeaturedImageUrl] = useState<string | null>(null);
  // Campos SEO (override opcional; vacío = derivado en el render público)
  const [metaTitle, setMetaTitle] = useState('');
  const [metaDescription, setMetaDescription] = useState('');
  const [canonicalUrl, setCanonicalUrl] = useState('');
  const [ogTitle, setOgTitle] = useState('');
  const [ogDescription, setOgDescription] = useState('');
  const [ogImageId, setOgImageId] = useState<string | null>(null);
  const [ogImageUrl, setOgImageUrl] = useState<string | null>(null);
  const [robotsNoindex, setRobotsNoindex] = useState(false);
  const [focusKeyword, setFocusKeyword] = useState('');
  const [templateName, setTemplateName] = useState<string | null>(null);
  const [termInput, setTermInput] = useState('');

  // Metadatos 1:1
  const [podcastAudioUrl, setPodcastAudioUrl] = useState('');
  const [podcastAudioType, setPodcastAudioType] = useState('audio/mpeg');
  const [podcastDurationSeconds, setPodcastDurationSeconds] = useState<number | undefined>(undefined);
  const [podcastEpisodeNumber, setPodcastEpisodeNumber] = useState<number | undefined>(undefined);
  const [podcastSeasonNumber, setPodcastSeasonNumber] = useState<number | undefined>(undefined);
  const [podcastEpisodeType, setPodcastEpisodeType] = useState('');
  const [podcastExplicit, setPodcastExplicit] = useState(false);
  const [podcastGuid, setPodcastGuid] = useState('');

  const [softwareVersion, setSoftwareVersion] = useState('');
  const [softwareLicense, setSoftwareLicense] = useState('');
  const [softwareRepositoryUrl, setSoftwareRepositoryUrl] = useState('');
  const [softwareDownloadUrl, setSoftwareDownloadUrl] = useState('');
  const [softwareChangelogMd, setSoftwareChangelogMd] = useState('');
  const [softwareRequirementsMd, setSoftwareRequirementsMd] = useState('');
  const [softwarePlatform, setSoftwarePlatform] = useState('');
  const [softwareArchitecture, setSoftwareArchitecture] = useState('');

  const [baseline, setBaseline] = useState<PostDraftData>(EMPTY_DRAFT);

  const currentDraftData: PostDraftData = useMemo(
    () => ({
      slug,
      postType,
      title,
      summary,
      contentMd,
      postStatus,
      visibility,
      tutorialId,
      chapterOrder,
      featuredMediaId,
      featuredImageUrl,
      metaTitle,
      metaDescription,
      canonicalUrl,
      ogTitle,
      ogDescription,
      ogImageId,
      ogImageUrl,
      robotsNoindex,
      focusKeyword,
      templateName,
      termInput,
      podcastAudioUrl,
      podcastAudioType,
      podcastDurationSeconds,
      podcastEpisodeNumber,
      podcastSeasonNumber,
      podcastEpisodeType,
      podcastExplicit,
      podcastGuid,
      softwareVersion,
      softwareLicense,
      softwareRepositoryUrl,
      softwareDownloadUrl,
      softwareChangelogMd,
      softwareRequirementsMd,
      softwarePlatform,
      softwareArchitecture,
    }),
    [
      slug, postType, title, summary, contentMd, postStatus, visibility, tutorialId,
      chapterOrder, featuredMediaId, featuredImageUrl, metaTitle, metaDescription, canonicalUrl,
      ogTitle, ogDescription, ogImageId, ogImageUrl, robotsNoindex, focusKeyword, templateName, termInput, podcastAudioUrl,
      podcastAudioType, podcastDurationSeconds, podcastEpisodeNumber, podcastSeasonNumber,
      podcastEpisodeType, podcastExplicit, podcastGuid, softwareVersion, softwareLicense,
      softwareRepositoryUrl, softwareDownloadUrl, softwareChangelogMd, softwareRequirementsMd,
      softwarePlatform, softwareArchitecture,
    ],
  );

  const baselineJson = useMemo(() => JSON.stringify(baseline), [baseline]);
  const isDirty = JSON.stringify(currentDraftData) !== baselineJson;

  useDraftAutosave({
    key: draftKey,
    data: currentDraftData,
    enabled: autosaveEnabled && isDirty,
  });
  // Guard de navegación SPA: con cambios sin guardar, el data router
  // bloquea la salida y este componente pide confirmación (abajo).
  // La función lee refs para no bloquear la navegación posterior a
  // guardar: `savedRef` ya es true en ese momento aunque el baseline
  // aún no se haya re-renderizado.
  const isDirtyRef = useRef(false);
  useEffect(() => {
    isDirtyRef.current = isDirty;
  }, [isDirty]);
  const blocker = useBlocker(() => isDirtyRef.current && !savedRef.current);
  useUnsavedChangesWarning(isDirty);

  const applyDraftData = useCallback((data: PostDraftData): void => {
    setSlug(data.slug);
    setPostType(data.postType);
    setTitle(data.title);
    setSummary(data.summary);
    setContentMd(data.contentMd);
    setPostStatus(data.postStatus);
    setVisibility(data.visibility);
    setTutorialId(data.tutorialId);
    setChapterOrder(data.chapterOrder);
    setFeaturedMediaId(data.featuredMediaId);
    setFeaturedImageUrl(data.featuredImageUrl);
    setMetaTitle(data.metaTitle);
    setMetaDescription(data.metaDescription);
    setCanonicalUrl(data.canonicalUrl);
    setOgTitle(data.ogTitle);
    setOgDescription(data.ogDescription);
    setOgImageId(data.ogImageId);
    setOgImageUrl(data.ogImageUrl);
    setRobotsNoindex(data.robotsNoindex);
    setFocusKeyword(data.focusKeyword);
    setTemplateName(data.templateName);
    setTermInput(data.termInput);
    setPodcastAudioUrl(data.podcastAudioUrl);
    setPodcastAudioType(data.podcastAudioType);
    setPodcastDurationSeconds(data.podcastDurationSeconds);
    setPodcastEpisodeNumber(data.podcastEpisodeNumber);
    setPodcastSeasonNumber(data.podcastSeasonNumber);
    setPodcastEpisodeType(data.podcastEpisodeType);
    setPodcastExplicit(data.podcastExplicit);
    setPodcastGuid(data.podcastGuid);
    setSoftwareVersion(data.softwareVersion);
    setSoftwareLicense(data.softwareLicense);
    setSoftwareRepositoryUrl(data.softwareRepositoryUrl);
    setSoftwareDownloadUrl(data.softwareDownloadUrl);
    setSoftwareChangelogMd(data.softwareChangelogMd);
    setSoftwareRequirementsMd(data.softwareRequirementsMd);
    setSoftwarePlatform(data.softwarePlatform);
    setSoftwareArchitecture(data.softwareArchitecture);
  }, []);

  return {
    slug, postType, title, summary, contentMd, postStatus, visibility, tutorialId,
    chapterOrder, featuredMediaId, featuredImageUrl, metaTitle, metaDescription,
    canonicalUrl, ogTitle, ogDescription, ogImageId, ogImageUrl, robotsNoindex,
    focusKeyword, templateName, termInput, podcastAudioUrl, podcastAudioType, podcastDurationSeconds,
    podcastEpisodeNumber, podcastSeasonNumber, podcastEpisodeType, podcastExplicit,
    podcastGuid, softwareVersion, softwareLicense, softwareRepositoryUrl,
    softwareDownloadUrl, softwareChangelogMd, softwareRequirementsMd, softwarePlatform,
    softwareArchitecture,
    setSlug, setPostType, setTitle, setSummary, setContentMd, setPostStatus,
    setVisibility, setTutorialId, setChapterOrder, setFeaturedMediaId,
    setFeaturedImageUrl, setMetaTitle, setMetaDescription, setCanonicalUrl, setOgTitle,
    setOgDescription, setOgImageId, setOgImageUrl, setRobotsNoindex, setFocusKeyword,
    setTemplateName, setTermInput, setPodcastAudioUrl, setPodcastAudioType, setPodcastDurationSeconds,
    setPodcastEpisodeNumber, setPodcastSeasonNumber, setPodcastEpisodeType,
    setPodcastExplicit, setPodcastGuid, setSoftwareVersion, setSoftwareLicense,
    setSoftwareRepositoryUrl, setSoftwareDownloadUrl, setSoftwareChangelogMd,
    setSoftwareRequirementsMd, setSoftwarePlatform, setSoftwareArchitecture,
    applyDraftData, currentDraftData, isDirty, baseline, setBaseline, blocker,
  };
}
